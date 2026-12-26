import { expect, test } from "bun:test";
import {
	type ImportItemDraft,
	RuntimeRequestError,
} from "@bittery/client-runtime/client";
import type {
	ImportUpload,
	OperationProjection,
	RuntimeErrorCode,
} from "@bittery/client-runtime/protocol";
import { type ImportMarks, ImportRun } from "./import-run";

const draft = (title: string, category = "login") =>
	({
		draft: { category, data: { title } },
		favorite: false,
	}) as ImportItemDraft;
const drafts = (count: number) =>
	Array.from({ length: count }, (_, index) => draft(`Item ${index}`));
const here = () => new AbortController().signal;
/** Everything that waits for nobody else has happened. */
const settled = () => new Promise((done) => setTimeout(done));
/** Somebody has left the page, and nothing else went wrong. */
const left = { name: "AbortError" };

type Resolution = OperationProjection["resolution"];
type Part = ConstructorParameters<typeof ImportRun>[2][number];
/** Where nothing else is said, nobody else sees the Vault. */
type OwnPart = Omit<Part, "isShared"> & Partial<Pick<Part, "isShared">>;

/** A Core that keeps what it accepts. The Server answers each batch with `decide`. */
function core({
	decide = () => "applied",
	isSlow = false,
	showsNewVaults = true,
	refuses = [],
}: {
	decide?: (batch: number) => Resolution;
	/** The Server answers only when the test says so. */
	isSlow?: boolean;
	/** Otherwise Core says that they are there, and shows them only later. */
	showsNewVaults?: boolean;
	/** Core takes none of the next batches, for these reasons. */
	refuses?: RuntimeErrorCode[];
} = {}) {
	/** In the order in which Core has accepted them. */
	let operations: OperationProjection[] = [];
	/** The batches, each with its own number of Items. */
	const sent: { operationId: string; count: number }[] = [];
	const listeners = new Set<() => void>();
	let revision = 0;
	const batches: { vaultId: string; titles: string[] }[] = [];
	/** What lies in the Vaults, as Core shows it. */
	const items: { vaultId: string; data: object; itemId?: string }[] = [];
	const vaults: string[] = [];
	/** The Vaults that Core shows. */
	const shown = new Map<string, object>();
	const gone = new Set<string>();
	const shortForms: Record<string, unknown> = {};
	const accept = (
		kind: OperationProjection["kind"],
		resolution: Resolution,
		importedCount: number | null,
		reservedId?: string,
	) => {
		revision += 1;
		// Core shows them by their ids, which say nothing about the order.
		const operationId = reservedId ?? `operation-${1_000 - revision}`;
		operations.push({
			operationId,
			kind,
			resolution,
			importedCount,
			rejectionCode: null,
		});
		return { operationId, replicaRevision: String(revision) };
	};
	/** What the Server says about a batch. Only what it has taken has a number. */
	const answered = (each: OperationProjection): OperationProjection => {
		const batch = sent.findIndex((it) => it.operationId === each.operationId);
		if (batch < 0) return each;
		const resolution = decide(batch + 1);
		const count = sent[batch]?.count ?? null;
		return {
			...each,
			resolution,
			importedCount: resolution === "applied" ? count : null,
		};
	};
	const show = async (next: OperationProjection[]) => {
		revision += 1;
		operations = next;
		for (const listener of listeners) listener();
		await settled();
	};
	const uploaded: string[] = [];
	const attempts: ImportUpload[] = [];
	const runtime: ConstructorParameters<typeof ImportRun>[0] = {
		operations: () => ({
			getSnapshot: () => ({
				state: "ready",
				value: {
					accountId: "account",
					operations: [...operations].sort((a, b) =>
						a.operationId.localeCompare(b.operationId),
					),
					replicaRevision: String(revision),
				},
			}),
			subscribe: (listener) => {
				listeners.add(listener);
				return () => listeners.delete(listener);
			},
		}),
		items: () => ({
			getSnapshot: () => ({
				state: "ready",
				value: {
					items,
					vaults: [...shown].map(([vaultId, more]) => ({
						vaultId,
						vaultType: "personal",
						role: "owner",
						...more,
					})),
					lastUsed: { items: {}, vaults: {} },
					// It only moves when something about them has changed.
					replicaRevision: "0",
				} as never,
			}),
			subscribe: (listener) => {
				listeners.add(listener);
				return () => listeners.delete(listener);
			},
		}),
		createVault: async ({ name, shortForm }) => {
			const vaultId = `vault of ${name}`;
			vaults.push(name);
			if (showsNewVaults) shown.set(vaultId, {});
			if (shortForm) shortForms[vaultId] = shortForm;
			const resolution = isSlow ? "pending" : "applied";
			return { vaultId, ...accept("createVault", resolution, null) };
		},
		updateVault: async ({ vaultId, shortForm }) => {
			if (shortForm?.type === "set") shortForms[vaultId] = shortForm.value;
			return undefined as never;
		},
		uploadAttachment: async ({ itemId, vaultId, name, importFile }, file) => {
			if (importFile) attempts.push(importFile);
			if (name === "retry" && attempts.length === 1)
				throw new RuntimeRequestError("RETRYABLE_TRANSPORT", "offline");
			if (name === "broken")
				throw new RuntimeRequestError("NOT_APPLIED", "upload declined");
			uploaded.push([itemId, vaultId, name, await file.text()].join("/"));
			return { attachmentId: "id", replicaRevision: "2" };
		},
		planImportBatch: async ({ reservation, count }) => {
			const operationId = reservation ?? `operation-${999 - revision}`;
			const start = reservation
				? sent
						.slice(
							0,
							sent.findIndex((b) => b.operationId === reservation),
						)
						.reduce((n, b) => n + b.count, 0)
				: 0;
			const itemIds = Array.from(
				{ length: count },
				(_, i) => `Item ${start + i}`,
			);
			const present = itemIds.filter((id) =>
				items.some((item) => item.itemId === id),
			).length;
			const known = operations.some((op) => op.operationId === operationId);
			const action = !reservation
				? "send"
				: known || present === count
					? "follow"
					: present
						? "unclear"
						: "send";
			return { action, operationId, itemIds, reservation: operationId };
		},
		importItems: async (input) => {
			const titles = input.items.map(({ draft }) => draft.data.title);
			const isNote = ({ draft }: ImportItemDraft) =>
				draft.category === "secure-note";
			if (input.items.some((it) => isNote(it) && !("note" in it.draft.data)))
				throw new RuntimeRequestError("INVARIANT_VIOLATION", "wrong request");
			if (gone.has(input.vaultId))
				throw new RuntimeRequestError("INVARIANT_VIOLATION", "no such Vault");
			const refusal = refuses.shift();
			if (refusal) throw new RuntimeRequestError(refusal, "refused");
			if (titles.includes("too large"))
				throw new RuntimeRequestError("SIZE_REJECTED", "too large");
			batches.push({ vaultId: input.vaultId, titles });
			items.push(
				...input.items.map(({ draft }) => ({
					vaultId: input.vaultId,
					itemId: draft.data.title,
					data: draft,
				})),
			);
			const accepted = accept(
				"importItems",
				"pending",
				null,
				input.reservation ?? undefined,
			);
			const { operationId } = accepted;
			sent.push({ operationId, count: titles.length });
			if (!isSlow)
				operations = operations.map((each) =>
					each.operationId === operationId ? answered(each) : each,
				);
			return { itemIds: titles, vaultId: input.vaultId, ...accepted };
		},
	};
	return {
		batches,
		uploaded,
		attempts,
		items,
		vaults,
		shown,
		takeAway: (vaultId: string) => {
			shown.delete(vaultId);
			gone.add(vaultId);
		},
		shortForms,
		/** Everything up to this batch is with Core. */
		handedOver: async (count: number) => {
			while (batches.length < count) await settled();
			await settled();
		},
		/** What a page finds that opens now, once it has asked Core. */
		reopened: (marks: ImportMarks | undefined) => stored(marks),
		/** So many other changes that Core keeps no answer to an import any more. */
		forgetAnswers: () => {
			operations = [];
		},
		/** The Server has these batches, and Core has not read the Account again yet. */
		reach: (count: number) => {
			const reached = sent.slice(0, count).map((it) => it.operationId);
			return show(
				operations.map((each) => ({
					...each,
					importedCount: reached.includes(each.operationId)
						? answered(each).importedCount
						: null,
				})),
			);
		},
		/** The Server answers everything. Core keeps what was refused, and so many of the others. */
		answer: (kept = 100) => {
			const all = operations.map(answered);
			const applied = all.filter((it) => it.resolution === "applied");
			const left = applied.slice(0, Math.max(0, applied.length - kept));
			return show(all.filter((each) => !left.includes(each)));
		},
		run: (
			parts: readonly OwnPart[],
			onMarks?: (marks: ImportMarks) => void,
			begun?: ImportMarks,
		) => {
			for (const { vaultId } of parts)
				if (vaultId && !shown.has(vaultId)) shown.set(vaultId, {});
			return new ImportRun(
				runtime,
				"account",
				parts.map((part) => ({ isShared: false, ...part })),
				onMarks,
				begun,
			);
		},
	};
}

test("each Vault of the file goes where the person said, in batches", async () => {
	const { run, batches, vaults } = core();
	const seen: number[] = [];
	const importing = run([
		{ name: "Work", vaultId: "work", items: drafts(201) },
		{ name: "Club", vaultId: null, items: drafts(2) },
	]);
	const report = await importing.go(here(), () =>
		seen.push(importing.progress.done),
	);
	expect(vaults).toEqual(["Club"]);
	expect(
		batches.map(({ vaultId, titles }) => [vaultId, titles.length]),
	).toEqual([
		["work", 200],
		["work", 1],
		["vault of Club", 2],
	]);
	expect([...new Set(seen)]).toEqual([0, 200, 201, 203]);
	expect(report).toEqual({
		importedCount: 203,
		vaultCount: 2,
		shortFormCount: 0,
		failures: [],
		unclear: [],
	});
});

/** Core keeps the order, so nothing is left to hold and nothing is lost with the page. */
test("a new Vault takes its Items before the Server has it", async () => {
	const { run, batches, handedOver } = core({ isSlow: true });
	const importing = run([{ name: "Club", vaultId: null, items: drafts(201) }]);
	const going = importing.go(here(), () => {});
	await Promise.race([
		handedOver(2),
		new Promise((end) => setTimeout(end, 500)),
	]);
	expect(
		batches.map(({ vaultId, titles }) => [vaultId, titles.length]),
	).toEqual([
		["vault of Club", 200],
		["vault of Club", 1],
	]);
	expect(importing.progress.isHandedOver).toBe(true);
	importing.hold();
	expect(await going).toBeNull();
});

test("held and gone on, it brings everything once", async () => {
	const { run, batches } = core({
		decide: (batch) => {
			if (batch === 2) importing.hold();
			return "applied";
		},
	});
	const importing = run([{ name: "Work", vaultId: null, items: drafts(601) }]);
	expect(await importing.go(here(), () => {})).toBeNull();
	expect(importing.progress).toEqual({
		name: "Work",
		done: 400,
		total: 601,
		isHandedOver: false,
	});
	const report = await importing.go(here(), () => {});
	expect(report?.importedCount).toBe(601);
	const titles = batches.flatMap((batch) => batch.titles);
	expect(new Set(titles).size).toBe(601);
	expect(titles).toHaveLength(601);
});

test("what cannot be saved does not take the rest along", async () => {
	const large = core();
	expect(
		await large
			.run([
				{
					name: "Work",
					vaultId: "work",
					items: [...drafts(3), draft("too large"), ...drafts(2)],
				},
			])
			.go(here(), () => {}),
	).toEqual({
		importedCount: 5,
		vaultCount: 1,
		shortFormCount: 0,
		failures: [{ name: "Work", count: 1 }],
		unclear: [],
	});

	const refused = core({
		decide: (batch) => (batch === 2 ? "rejected" : "applied"),
	});
	expect(
		await refused
			.run([
				{ name: "Work", vaultId: "work", items: drafts(201) },
				{ name: "Club", vaultId: "club", items: drafts(1) },
			])
			.go(here(), () => {}),
	).toEqual({
		importedCount: 201,
		vaultCount: 2,
		shortFormCount: 0,
		failures: [{ name: "Work", count: 1 }],
		unclear: [],
	});

	// A note without a text is no note for Core, and nobody invents one.
	const sparse = core();
	const report = await sparse
		.run([
			{ name: "Notes", vaultId: "notes", items: [draft("a", "secure-note")] },
		])
		.go(here(), () => {});
	expect(report?.importedCount).toBe(0);
	expect(sparse.batches).toHaveLength(0);
});

test("whoever leaves the page ends the import behind the last batch", async () => {
	const leaving = new AbortController();
	const { run, batches } = core({
		decide: (batch) => {
			if (batch === 1) leaving.abort();
			return "applied";
		},
	});
	const importing = run([
		{ name: "Work", vaultId: "work", items: drafts(401) },
	]);
	await expect(importing.go(leaving.signal, () => {})).rejects.toMatchObject(
		left,
	);
	expect(batches).toHaveLength(1);
});

/** What a Device still knows after its page was closed. */
const stored = (marks: ImportMarks | undefined): ImportMarks =>
	JSON.parse(JSON.stringify(marks));

test("after the page was closed it goes on behind the last batch", async () => {
	const closed = new AbortController();
	const { run, batches, vaults, shortForms } = core({
		decide: (batch) => {
			if (batch === 2) closed.abort();
			return "applied";
		},
	});
	const parts = [
		{ name: "Work", vaultId: "work", shortForm: "AB", items: drafts(201) },
		{ name: "Club", vaultId: null, shortForm: "CD", items: drafts(3) },
	];
	let marks: ImportMarks | undefined;
	await expect(
		run(parts, (next) => {
			marks = stored(next);
		}).go(closed.signal, () => {}),
	).rejects.toMatchObject(left);
	expect(batches).toHaveLength(2);

	const second = run(parts, () => {}, stored(marks));
	// Nobody has heard yet whether the last one has arrived.
	expect(second.progress).toMatchObject({
		name: "Work",
		done: 200,
		total: 204,
	});
	expect(await second.go(here(), () => {})).toEqual({
		importedCount: 204,
		vaultCount: 2,
		shortFormCount: 2,
		failures: [],
		unclear: [],
	});
	expect(batches.map(({ titles }) => titles.length)).toEqual([200, 1, 3]);
	// Nor does a Vault come twice.
	expect(vaults).toEqual(["Club"]);
	expect(shortForms).toEqual({ work: "AB", "vault of Club": "CD" });
});

/** An import of 401 Items whose page closed while the last one was on its way. */
async function closedWhileSending(client: ReturnType<typeof core>) {
	const parts = [{ name: "Work", vaultId: "work", items: drafts(401) }];
	const seen: ImportMarks[] = [];
	await client
		.run(parts, (marks) => seen.push(stored(marks)))
		.go(here(), () => {});
	const sending = seen.filter(({ sent }) => sent).at(-1);
	return { parts, sending };
}

test("a batch that was on its way when the page closed comes once", async () => {
	const client = core();
	const { parts, sending } = await closedWhileSending(client);
	const goOn = () =>
		client.run(parts, () => {}, client.reopened(sending)).go(here(), () => {});
	// Core has it already.
	expect(await goOn()).toMatchObject({ importedCount: 401, unclear: [] });
	// It is long there, and Core does not say so any more.
	client.forgetAnswers();
	expect(await goOn()).toMatchObject({ importedCount: 401, unclear: [] });
	expect(client.batches).toHaveLength(3);

	// Core never got it.
	const other = core();
	await other
		.run(parts, () => {}, other.reopened(sending))
		.go(here(), () => {});
	expect(other.batches.map(({ titles }) => titles)).toEqual([["Item 400"]]);
});

test("what looks the same and was there before does not count as a batch that has come", async () => {
	const { run, items, batches, reopened } = core();
	const parts = [{ name: "Work", vaultId: "work", items: drafts(2) }];
	items.push(
		...drafts(2).map(({ draft }) => ({ vaultId: "work", data: draft })),
	);
	const begun = {
		parts: [
			{
				vaultId: "work",
				isShared: false,
				earlierVaultIds: [],
				next: 0,
				underWay: [],
				missing: 0,
				unclear: 0,
				isTidied: false,
				isReady: true,
			},
		],
		sent: { part: 0, count: 2, reservation: "never-sent" },
	};
	expect(
		await run(parts, () => {}, reopened(begun)).go(here(), () => {}),
	).toMatchObject({ importedCount: 2, unclear: [] });
	expect(batches).toHaveLength(1);
});

test("a batch of which only some Items are there is open, and it is not sent again", async () => {
	const client = core();
	const parts = [{ name: "Work", vaultId: "work", items: drafts(3) }];
	const seen: ImportMarks[] = [];
	await client
		.run(parts, (marks) => seen.push(stored(marks)))
		.go(here(), () => {});
	const sending = seen.find(({ sent }) => sent);
	client.forgetAnswers();
	// Somebody has given one of them another name since.
	client.items[0] = { vaultId: "work", data: draft("Bakery").draft };
	expect(
		await client
			.run(parts, () => {}, client.reopened(sending))
			.go(here(), () => {}),
	).toEqual({
		importedCount: 0,
		vaultCount: 0,
		shortFormCount: 0,
		failures: [],
		unclear: [{ name: "Work", count: 3 }],
	});
	expect(client.batches).toHaveLength(1);
});

test("an Account that locks stops the import, and nothing counts as missing", async () => {
	const { run, batches } = core({ refuses: ["AUTHENTICATION_REQUIRED"] });
	const importing = run([{ name: "Work", vaultId: "work", items: drafts(3) }]);
	expect(await importing.go(here(), () => {})).toBeNull();
	expect(importing.progress.done).toBe(0);
	expect((await importing.go(here(), () => {}))?.importedCount).toBe(3);
	expect(batches).toHaveLength(1);
});

test("Core gets all batches of a Vault before it has to read the Account again", async () => {
	const { run, handedOver, batches, answer } = core({ isSlow: true });
	const importing = run([
		{ name: "Work", vaultId: "work", items: drafts(1001) },
		{ name: "Club", vaultId: "club", items: drafts(1) },
	]);
	const importedAll = importing.go(here(), () => {});
	await handedOver(6);
	expect(batches).toHaveLength(6);
	// What is only on its way is not there yet.
	expect(importing.progress).toMatchObject({ name: "Work", done: 0 });
	expect(importing.progress.isHandedOver).toBe(false);
	await answer();
	expect(importing.progress).toEqual({
		name: "Club",
		done: 1001,
		total: 1002,
		isHandedOver: true,
	});
	await handedOver(7);
	await answer();
	expect((await importedAll)?.importedCount).toBe(1002);
});

test("the number goes up with each batch that the Server has, and the end waits for the Items", async () => {
	const { run, handedOver, reach, answer } = core({ isSlow: true });
	let marks: ImportMarks | undefined;
	const parts = [{ name: "Work", vaultId: "work", items: drafts(401) }];
	const importing = run(parts, (next) => {
		marks = stored(next);
	});
	const seen: number[] = [];
	let isOver = false;
	const importedAll = importing
		.go(here(), () => seen.push(importing.progress.done))
		.finally(() => {
			isOver = true;
		});
	await handedOver(3);
	for (const count of [1, 2, 3]) await reach(count);
	expect([...new Set(seen)]).toEqual([0, 200, 400, 401]);
	expect(isOver).toBe(false);
	// Whoever comes back now sees the same.
	expect(run(parts, () => {}, marks).progress.done).toBe(401);
	await answer();
	expect((await importedAll)?.importedCount).toBe(401);
});

test("a Vault with more batches than Core keeps answers comes to its end", async () => {
	const { run, handedOver, answer } = core({ isSlow: true });
	const importing = run([
		{ name: "Work", vaultId: "work", items: drafts(1001) },
	]);
	const importedAll = importing.go(here(), () => {});
	await handedOver(6);
	await answer(2);
	expect((await importedAll)?.importedCount).toBe(1001);
});

test("whoever comes back while Core still sends waits for that, and hears what was refused", async () => {
	const closed = new AbortController();
	const { run, handedOver, batches, answer } = core({
		isSlow: true,
		decide: (batch) => (batch === 2 ? "rejected" : "applied"),
	});
	const parts = [{ name: "Work", vaultId: "work", items: drafts(401) }];
	let marks: ImportMarks | undefined;
	const first = run(parts, (next) => {
		marks = stored(next);
	}).go(closed.signal, () => {});
	await handedOver(3);
	closed.abort();
	await expect(first).rejects.toMatchObject(left);

	const second = run(parts, () => {}, marks);
	expect(second.progress).toMatchObject({ done: 0, isHandedOver: true });
	const importedAll = second.go(here(), () => {});
	await handedOver(3);
	await answer();
	expect(await importedAll).toMatchObject({
		importedCount: 201,
		failures: [{ name: "Work", count: 200 }],
	});
	expect(batches).toHaveLength(3);
});

test("what Core has refused is not on its way, so the import of another file does not count for it", async () => {
	const { run, batches } = core({ refuses: ["STORAGE_UNAVAILABLE"] });
	let marks: ImportMarks | undefined;
	const first = run([{ name: "A", vaultId: "a", items: drafts(1) }], (next) => {
		marks = stored(next);
	});
	expect(await first.go(here(), () => {})).toBeNull();
	expect(marks?.sent).toBeUndefined();

	await run([{ name: "B", vaultId: "b", items: drafts(1) }]).go(
		here(),
		() => {},
	);
	const again = run(
		[{ name: "A", vaultId: "a", items: drafts(1) }],
		() => {},
		marks,
	);
	expect(await again.go(here(), () => {})).toMatchObject({ importedCount: 1 });
	expect(batches.map(({ vaultId }) => vaultId)).toEqual(["b", "a"]);
});

test("on hold nobody waits for the Server, and what Core has is not sent again", async () => {
	const { run, handedOver, batches, answer } = core({ isSlow: true });
	let marks: ImportMarks | undefined;
	const parts = [{ name: "Work", vaultId: "work", items: drafts(201) }];
	const importing = run(parts, (next) => {
		marks = stored(next);
	});
	const held = importing.go(here(), () => {});
	await handedOver(2);
	importing.hold();
	expect(await Promise.race([held, settled()])).toBeNull();
	expect(importing.progress).toMatchObject({ done: 0, isHandedOver: true });

	const second = run(parts, () => {}, marks).go(here(), () => {});
	await handedOver(2);
	await answer();
	expect(await second).toMatchObject({ importedCount: 201, failures: [] });
	expect(batches).toHaveLength(2);
});

test("two folders in one Vault are one Vault", async () => {
	const { run } = core();
	expect(
		await run([
			{ name: "Work", vaultId: "home", items: drafts(1) },
			{ name: "Club", vaultId: "home", items: drafts(1) },
		]).go(here(), () => {}),
	).toMatchObject({ importedCount: 2, vaultCount: 1 });
});

test("a batch in the middle that the Server refuses later counts for itself, also in a new Vault", async () => {
	const closed = new AbortController();
	const { run, handedOver, batches, vaults, reach, answer } = core({
		isSlow: true,
		decide: (batch) => (batch === 2 ? "rejected" : "applied"),
	});
	const parts = [{ name: "Work", vaultId: null, items: drafts(401) }];
	let marks: ImportMarks | undefined;
	const remember = (next: ImportMarks) => {
		marks = stored(next);
	};
	const first = run(parts, remember).go(closed.signal, () => {});
	await handedOver(3);
	closed.abort();
	await expect(first).rejects.toMatchObject(left);

	const second = run(parts, remember, stored(marks));
	const seen: number[] = [];
	const importedAll = second.go(here(), () => seen.push(second.progress.done));
	await handedOver(3);
	await reach(1);
	expect(second.progress.done).toBe(200);
	await reach(3);
	// Of the one in the middle nobody knows anything yet.
	expect(second.progress.done).toBe(201);
	await answer();
	expect(await importedAll).toEqual({
		importedCount: 201,
		vaultCount: 1,
		shortFormCount: 0,
		failures: [{ name: "Work", count: 200 }],
		unclear: [],
	});
	expect([...new Set(seen)]).toEqual([0, 200, 201, 401]);
	expect(vaults).toEqual(["Work"]);
	expect(
		batches.map(({ vaultId, titles }) => [vaultId, titles.length]),
	).toEqual([200, 200, 1].map((count) => ["vault of Work", count]));
});

for (const [what, now] of [
	["is shared since", { vaultType: "team" }],
	["takes nothing from this person any more", { role: "read-only" }],
	["is gone", null],
] as const)
	test(`nothing goes to a Vault that ${what}, also in the middle of an import`, async () => {
		const { run, shown, takeAway, batches } = core({
			decide: (batch) => {
				if (batch === 1 && now) shown.set("work", now);
				if (batch === 1 && !now) takeAway("work");
				return "applied";
			},
		});
		const importing = run([
			{ name: "Work", vaultId: "work", items: drafts(201) },
			{ name: "Club", vaultId: "club", items: drafts(1) },
		]);
		expect(await importing.go(here(), () => {})).toBeNull();
		expect(importing.homeless).toEqual([{ index: 0, count: 1 }]);
		expect(batches.map(({ titles }) => titles.length)).toEqual([200]);
	});

test("a new Vault that Core does not show yet is no question, and it is one if it goes after that", async () => {
	const { run, takeAway, batches } = core({
		showsNewVaults: false,
		decide: (batch) => {
			if (batch === 2) takeAway("vault of Work");
			return "applied";
		},
	});
	const importing = run([{ name: "Work", vaultId: null, items: drafts(401) }]);
	expect(await importing.go(here(), () => {})).toBeNull();
	expect(batches).toHaveLength(2);
	expect(importing.homeless).toEqual([{ index: 0, count: 1 }]);
});

test("a Vault that other people saw when somebody chose it is no question", async () => {
	const { run, shown } = core();
	shown.set("work", { vaultType: "team", role: "member" });
	const parts = [
		{ name: "Work", vaultId: "work", isShared: true, items: drafts(1) },
	];
	expect(await run(parts).go(here(), () => {})).toMatchObject({
		importedCount: 1,
	});
});

test("a Vault of the file whose rest went somewhere else is in both", async () => {
	const { run, shown } = core();
	shown.set("club", {});
	const report = await run(
		[{ name: "Work", vaultId: "work", items: drafts(3) }],
		() => {},
		{
			parts: [
				{
					vaultId: "club",
					isShared: false,
					earlierVaultIds: ["work"],
					next: 2,
					underWay: [],
					missing: 0,
					unclear: 0,
					isTidied: false,
					isReady: false,
				},
			],
		},
	).go(here(), () => {});
	expect(report).toMatchObject({ importedCount: 3, vaultCount: 2 });
});

function withFiles(index: number, ...files: File[]): OwnPart {
	const items = drafts(index + 1);
	return {
		name: "Work",
		vaultId: "work",
		items,
		files: new Map([[index, files]]),
	};
}

test("an attachment follows its row across batches and a failed upload stays visible", async () => {
	const { run, uploaded } = core();
	const report = await run([
		withFiles(
			200,
			new File(["example"], "readme.txt"),
			new File(["bad"], "broken"),
		),
	]).go(here(), () => {});
	expect(uploaded).toEqual(["Item 200/work/readme.txt/example"]);
	expect(report).toMatchObject({ importedCount: 201, missingFiles: 1 });
});

test("resuming with two equally sized files of one name still uploads the second", async () => {
	const { run, items, uploaded } = core();
	const part = withFiles(
		0,
		new File(["first"], "same.txt"),
		new File(["other"], "same.txt"),
	);
	let marks: ImportMarks | undefined;
	const first = run([part], (value) => {
		marks = value;
	});
	await first.go(here(), () => {
		if (uploaded.length === 1) first.hold();
	});
	expect(uploaded).toEqual(["Item 0/work/same.txt/first"]);
	Object.assign(items[0] ?? {}, {
		attachments: [{ name: "same.txt", fileSize: 5 }],
	});
	const report = await run([part], undefined, marks).go(here(), () => {});
	expect(uploaded).toEqual([
		"Item 0/work/same.txt/first",
		"Item 0/work/same.txt/other",
	]);
	expect(report?.missingFiles).toBeUndefined();
});

test("an existing file of the same length and name does not prove receipt", async () => {
	const client = core();
	const part = withFiles(0, new File(["abc"], "a.bin"));
	const report = await client.run([part]).go(here(), () => {
		if (client.items[0])
			Object.assign(client.items[0], {
				attachments: [
					{ attachmentId: "different", name: "a.bin", fileSize: 3 },
				],
			});
	});
	expect(report?.missingFiles).toBeUndefined();
	expect(client.uploaded).toEqual(["Item 0/work/a.bin/abc"]);
});
test("a lost batch reply keeps the attachment target even if Core no longer lists the operation", async () => {
	for (const expired of [false, true]) {
		const client = core();
		const part = withFiles(0, new File(["abc"], "a.bin"));
		let sending: ImportMarks | undefined;
		const first = client.run([part], (marks) => {
			if (marks.sent) sending = stored(marks);
		});
		await first.go(here(), () => {
			if (client.batches.length) first.hold();
		});
		expect(client.uploaded.length).toBe(0);
		if (expired) client.forgetAnswers();
		const resume = client.run([part], () => {}, client.reopened(sending));
		const report = await resume.go(here(), () => {});
		expect(report?.importedCount).toBe(1);
		expect(client.batches).toHaveLength(1);
		expect(client.uploaded).toEqual(["Item 0/work/a.bin/abc"]);
	}
});
test("a lost connection keeps the file queued and requests verification only on retry", async () => {
	const client = core();
	const part = withFiles(0, new File(["abc"], "retry"));
	let mark: ImportMarks | undefined;
	const first = client.run([part], (marks) => {
		mark = stored(marks);
	});
	expect(await first.go(here(), () => {})).toBeNull();
	expect(first.progress.isHandedOver).toBe(false);
	const report = await client.run([part], undefined, mark).go(here(), () => {});
	expect(client.attempts.map(({ retry }) => retry)).toEqual([false, true]);
	expect(client.uploaded).toEqual(["Item 0/work/retry/abc"]);
	expect(report?.importedCount).toBe(1);
});
test("a resumed upload waits for Core to apply the batch after the server has counted it", async () => {
	const client = core({ isSlow: true });
	const parts = [withFiles(0, new File(["abc"], "a.bin"))];
	let mark: ImportMarks | undefined;
	const first = client.run(parts, (m) => {
		mark = stored(m);
	});
	const running = first.go(here(), () => {});
	await client.handedOver(1);
	await client.reach(1);
	first.hold();
	await running;
	const item = client.items.pop();
	const second = client.run(parts, undefined, mark);
	const running2 = second.go(here(), () => {});
	await settled();
	expect(client.attempts).toHaveLength(0);
	if (item) client.items.push(item);
	await client.answer();
	const report = await running2;
	expect(report?.importedCount).toBe(1);
	expect(client.uploaded).toEqual(["Item 0/work/a.bin/abc"]);
});

test("a missing attachment row cannot make another row of the same batch come twice", async () => {
	const client = core();
	const part = withFiles(0, new File(["abc"], "a.bin"));
	part.items = [...part.items, draft("Item 1")];
	let sending: ImportMarks | undefined;
	const first = client.run([part], (marks) => {
		if (marks.sent) sending = stored(marks);
	});
	await first.go(here(), () => {
		if (client.batches.length) first.hold();
	});
	client.items.shift();
	client.forgetAnswers();
	const report = await client
		.run([part], undefined, client.reopened(sending))
		.go(here(), () => {});
	expect(client.batches).toHaveLength(1);
	expect(client.uploaded).toHaveLength(0);
	expect(report?.unclear).toEqual([{ name: "Work", count: 2 }]);
});
test("a new Vault can receive its attachment before its view refreshes", async () => {
	const client = core({ showsNewVaults: false });
	const part = { ...withFiles(0, new File(["abc"], "a.bin")), vaultId: null };
	const report = await client.run([part]).go(here(), () => {});
	expect(client.uploaded).toEqual(["Item 0/vault of Work/a.bin/abc"]);
	expect(report?.missingFiles).toBeUndefined();
});

test("a Server that declines uploads does not prevent the remaining files or the final report", async () => {
	const client = core();
	const part = withFiles(
		0,
		new File(["no"], "broken"),
		new File(["yes"], "next"),
	);
	const report = await client.run([part]).go(here(), () => {});
	expect(client.uploaded).toEqual(["Item 0/work/next/yes"]);
	expect(report).toMatchObject({ importedCount: 1, missingFiles: 1 });
});

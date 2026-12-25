import { expect, test } from "bun:test";
import {
	type ImportItemDraft,
	RuntimeRequestError,
} from "@bittery/client-runtime/client";
import type { OperationProjection } from "@bittery/client-runtime/protocol";
import { validateRuntimeRequest } from "../../../client-runtime/generated/runtime-protocol/validator.js";
import { type BegunImport, withSent } from "./import-memory";
import { type ImportMarks, ImportRun } from "./import-run";

const draft = (title: string, category = "login") =>
	({
		draft: { category, data: { title } },
		favorite: false,
	}) as ImportItemDraft;
const drafts = (count: number) =>
	Array.from({ length: count }, (_, index) => draft(`Item ${index}`));
const here = () => new AbortController().signal;

/** A Core that keeps what it accepts. The Server answers each batch with `decide`. */
function core({
	decide = () => "applied" as OperationProjection["resolution"],
	isSlow = false,
}: {
	/** The Server answers only when the test says so. */
	isSlow?: boolean;
	decide?: (batch: number) => OperationProjection["resolution"];
} = {}) {
	let operations: OperationProjection[] = [];
	const listeners = new Set<() => void>();
	const slow = new Map<string, () => OperationProjection["resolution"]>();
	let revision = 0;
	const batches: { vaultId: string; titles: string[] }[] = [];
	/** What lies in the Vaults, as Core shows it. */
	const items: { vaultId: string; data: object }[] = [];
	const vaults: string[] = [];
	const shortForms: Record<string, unknown> = {};
	const settle = (
		kind: OperationProjection["kind"],
		resolution: OperationProjection["resolution"],
		count: number | null,
	) => {
		revision += 1;
		const operationId = `operation-${revision}`;
		operations.push({
			operationId,
			kind,
			resolution,
			importedCount: resolution === "applied" ? count : null,
		} as OperationProjection);
		return operationId;
	};
	const runtime = {
		operations: () => ({
			getSnapshot: () => ({
				state: "ready",
				value: { operations, replicaRevision: String(revision) },
			}),
			subscribe: (listener: () => void) => {
				listeners.add(listener);
				return () => listeners.delete(listener);
			},
		}),
		items: () => ({
			getSnapshot: () => ({ state: "ready", value: { items } }),
			subscribe: () => () => {},
		}),
		createVault: async (input: { name: string; shortForm: string | null }) => {
			const vaultId = `vault of ${input.name}`;
			vaults.push(input.name);
			if (input.shortForm) shortForms[vaultId] = input.shortForm;
			const operationId = settle("createVault", "applied", null);
			return {
				vaultId,
				operationId,
				replicaRevision: String(revision),
			};
		},
		updateVault: async (input: {
			vaultId: string;
			shortForm: { value: string };
		}) => {
			shortForms[input.vaultId] = input.shortForm.value;
		},
		importItems: async (input: {
			accountId: string;
			vaultId: string;
			items: ImportItemDraft[];
		}) => {
			const titles = input.items.map(({ draft }) => draft.data.title);
			if (!validateRuntimeRequest({ type: "importItems", ...input }))
				throw new RuntimeRequestError("INVARIANT_VIOLATION", "wrong request");
			if (titles.includes("too large"))
				throw new RuntimeRequestError("SIZE_REJECTED", "too large");
			batches.push({ vaultId: input.vaultId, titles });
			items.push(
				...input.items.map(({ draft }) => ({
					vaultId: input.vaultId,
					data: draft,
				})),
			);
			const batch = batches.length;
			const operationId = settle(
				"importItems",
				isSlow ? "pending" : decide(batch),
				titles.length,
			);
			slow.set(operationId, () => decide(batch));
			return {
				itemIds: titles,
				operationId,
				replicaRevision: String(revision),
			};
		},
	};
	return {
		batches,
		items,
		vaults,
		shortForms,
		/** What a page finds that opens now, once it has asked Core. */
		reopened: (marks: ImportMarks | undefined) =>
			withSent(stored(marks) as BegunImport, operations),
		/** So many other changes that Core keeps no answer to an import any more. */
		forgetAnswers: () => {
			operations = [];
		},
		/** The Server has these batches, and Core has not read the Account again yet. */
		reach: async (count: number) => {
			revision += 1;
			operations = operations.map((each, index) => ({
				...each,
				importedCount:
					index < count ? (batches[index]?.titles.length ?? null) : null,
			}));
			for (const listener of listeners) listener();
			await new Promise((done) => setTimeout(done, 5));
		},
		/** The Server answers everything. Core says so at once, and keeps only so many answers. */
		answer: async (kept = 100) => {
			revision += 1;
			const settled = operations.map((each, index) => ({
				...each,
				resolution: slow.get(each.operationId)?.() ?? each.resolution,
				importedCount: batches[index]?.titles.length ?? null,
			}));
			operations = settled.slice(-kept);
			for (const listener of listeners) listener();
			await new Promise((done) => setTimeout(done, 5));
		},
		run: (
			parts: ConstructorParameters<typeof ImportRun>[2],
			onMarks?: (marks: ImportMarks) => void,
			begun?: ImportMarks,
		) =>
			new ImportRun(
				runtime as unknown as ConstructorParameters<typeof ImportRun>[0],
				"account",
				parts,
				onMarks,
				begun,
			),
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
	const left = new AbortController();
	const { run, batches } = core({
		decide: (batch) => {
			if (batch === 1) left.abort();
			return "applied";
		},
	});
	const importing = run([
		{ name: "Work", vaultId: "work", items: drafts(401) },
	]);
	await expect(importing.go(left.signal, () => {})).rejects.toThrow();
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
	).rejects.toThrow();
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
				next: 0,
				underWay: [],
				missing: 0,
				unclear: 0,
				isTidied: false,
				isReady: true,
			},
		],
		sent: { part: 0, count: 2, knownIds: [], alike: 2 },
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
	const { run, batches } = core();
	const importing = run([{ name: "Work", vaultId: "work", items: drafts(3) }]);
	const { runtime } = importing as unknown as {
		runtime: { importItems: () => Promise<unknown> };
	};
	const { importItems } = runtime;
	runtime.importItems = async () => {
		throw new RuntimeRequestError("AUTHENTICATION_REQUIRED", "locked");
	};
	expect(await importing.go(here(), () => {})).toBeNull();
	expect(importing.progress.done).toBe(0);
	runtime.importItems = importItems;
	expect((await importing.go(here(), () => {}))?.importedCount).toBe(3);
	expect(batches).toHaveLength(1);
});

const soon = () => new Promise((done) => setTimeout(done, 5));

test("Core gets all batches of a Vault before it has to read the Account again", async () => {
	const { run, batches, answer } = core({ isSlow: true });
	const importing = run([
		{ name: "Work", vaultId: "work", items: drafts(1001) },
		{ name: "Club", vaultId: "club", items: drafts(1) },
	]);
	const importedAll = importing.go(here(), () => {});
	await soon();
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
	await answer();
	expect((await importedAll)?.importedCount).toBe(1002);
});

test("the number goes up with each batch that the Server has, and the end waits for the Items", async () => {
	const { run, reach, answer } = core({ isSlow: true });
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
	await soon();
	for (const count of [1, 2, 3]) await reach(count);
	expect([...new Set(seen)]).toEqual([0, 200, 400, 401]);
	expect(isOver).toBe(false);
	// Whoever comes back now sees the same.
	expect(run(parts, () => {}, marks).progress.done).toBe(401);
	await answer();
	expect((await importedAll)?.importedCount).toBe(401);
});

test("a Vault with more batches than Core keeps answers comes to its end", async () => {
	const { run, answer } = core({ isSlow: true });
	const importing = run([
		{ name: "Work", vaultId: "work", items: drafts(1001) },
	]);
	const importedAll = importing.go(here(), () => {});
	await soon();
	await answer(2);
	expect((await importedAll)?.importedCount).toBe(1001);
});

test("whoever comes back while Core still sends waits for that, and hears what was refused", async () => {
	const closed = new AbortController();
	const { run, batches, answer } = core({
		isSlow: true,
		decide: (batch) => (batch === 2 ? "rejected" : "applied"),
	});
	const parts = [{ name: "Work", vaultId: "work", items: drafts(401) }];
	let marks: ImportMarks | undefined;
	const first = run(parts, (next) => {
		marks = stored(next);
	}).go(closed.signal, () => {});
	await soon();
	closed.abort();
	await expect(first).rejects.toThrow();

	const second = run(parts, () => {}, marks);
	expect(second.progress).toMatchObject({ done: 0, isHandedOver: true });
	const importedAll = second.go(here(), () => {});
	await soon();
	await answer();
	expect(await importedAll).toMatchObject({
		importedCount: 201,
		failures: [{ name: "Work", count: 200 }],
	});
	expect(batches).toHaveLength(3);
});

test("what Core has refused is not on its way, so the import of another file does not count for it", async () => {
	const { run, batches } = core();
	let marks: ImportMarks | undefined;
	const first = run([{ name: "A", vaultId: "a", items: drafts(1) }], (next) => {
		marks = stored(next);
	});
	const { runtime } = first as unknown as {
		runtime: { importItems: () => Promise<unknown> };
	};
	const { importItems } = runtime;
	runtime.importItems = async () => {
		throw new RuntimeRequestError("STORAGE_UNAVAILABLE", "the disk is full");
	};
	expect(await first.go(here(), () => {})).toBeNull();
	runtime.importItems = importItems;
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
	const { run, batches, answer } = core({ isSlow: true });
	let marks: ImportMarks | undefined;
	const parts = [{ name: "Work", vaultId: "work", items: drafts(201) }];
	const importing = run(parts, (next) => {
		marks = stored(next);
	});
	const held = importing.go(here(), () => {});
	await soon();
	expect(batches).toHaveLength(2);
	importing.hold();
	expect(await Promise.race([held, soon()])).toBeNull();
	expect(importing.progress).toMatchObject({ done: 0, isHandedOver: true });

	const second = run(parts, () => {}, marks).go(here(), () => {});
	await soon();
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

import { expect, test } from "bun:test";
import {
	type ImportItemDraft,
	RuntimeRequestError,
} from "@bittery/client-runtime/client";
import type { OperationProjection } from "@bittery/client-runtime/protocol";
import { validateRuntimeRequest } from "../../../client-runtime/generated/runtime-protocol/validator.js";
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
}: {
	decide?: (batch: number) => OperationProjection["resolution"];
} = {}) {
	const operations: OperationProjection[] = [];
	const batches: { vaultId: string; titles: string[] }[] = [];
	const vaults: string[] = [];
	const shortForms: Record<string, unknown> = {};
	const settle = (
		kind: OperationProjection["kind"],
		resolution: OperationProjection["resolution"],
		count: number | null,
	) => {
		const operationId = `operation-${operations.length}`;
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
				value: { operations, replicaRevision: String(operations.length) },
			}),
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
				replicaRevision: String(operations.length),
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
			const operationId = settle(
				"importItems",
				decide(batches.length),
				titles.length,
			);
			return { itemIds: titles, operationId };
		},
	};
	return {
		batches,
		vaults,
		shortForms,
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
	expect(importing.progress).toEqual({ name: "Work", done: 400, total: 601 });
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
	expect(second.progress).toEqual({ name: "Club", done: 201, total: 204 });
	expect(await second.go(here(), () => {})).toEqual({
		importedCount: 204,
		vaultCount: 2,
		shortFormCount: 2,
		failures: [],
	});
	expect(batches.map(({ titles }) => titles.length)).toEqual([200, 1, 3]);
	// Nor does a Vault come twice.
	expect(vaults).toEqual(["Club"]);
	expect(shortForms).toEqual({ work: "AB", "vault of Club": "CD" });
});

test("a batch that was on its way when the page closed comes once", async () => {
	const parts = [{ name: "Work", vaultId: "work", items: drafts(401) }];
	const { run, batches } = core();
	const seen: ImportMarks[] = [];
	await run(parts, (marks) => seen.push(stored(marks))).go(here(), () => {});
	const sending = seen.filter(({ sent }) => sent).at(-1);

	// Core has it already.
	const report = await run(parts, () => {}, sending).go(here(), () => {});
	expect(report?.importedCount).toBe(401);
	expect(batches).toHaveLength(3);

	// Core never got it.
	const other = core();
	await other.run(parts, () => {}, sending).go(here(), () => {});
	expect(other.batches.map(({ titles }) => titles)).toEqual([["Item 400"]]);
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

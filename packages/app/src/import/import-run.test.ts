import { expect, test } from "bun:test";
import {
	type ImportItemDraft,
	RuntimeRequestError,
} from "@bittery/client-runtime/client";
import type { OperationProjection } from "@bittery/client-runtime/protocol";
import { validateRuntimeRequest } from "../../../client-runtime/generated/runtime-protocol/validator.js";
import { ImportRun } from "./import-run";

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
			getSnapshot: () => ({ state: "ready", value: { operations } }),
			subscribe: () => () => {},
		}),
		createVault: async ({ name }: { name: string }) => {
			vaults.push(name);
			return {
				vaultId: `vault of ${name}`,
				operationId: settle("createVault", "applied", null),
			};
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
			return {
				itemIds: titles,
				operationId: settle(
					"importItems",
					decide(batches.length),
					titles.length,
				),
			};
		},
	};
	return {
		batches,
		vaults,
		run: (parts: ConstructorParameters<typeof ImportRun>[2]) =>
			new ImportRun(
				runtime as unknown as ConstructorParameters<typeof ImportRun>[0],
				"account",
				parts,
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
	expect(seen).toEqual([0, 200, 201, 203]);
	expect(report).toEqual({ importedCount: 203, vaultCount: 2, failures: [] });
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

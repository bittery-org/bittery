import { afterEach, beforeEach, expect, mock, test } from "bun:test";
import type { OperationProjection } from "@bittery/client-runtime/protocol";
import { act, cleanup, renderHook } from "@testing-library/react";
import type { PartMark } from "./import-memory";

/** The locks of one browser: one holder for each name, and the others wait in line. */
const held = new Map<string, Promise<void>>();
const locks = {
	async request(
		name: string,
		{ ifAvailable = false }: { ifAvailable?: boolean },
		work: (lock: object | null) => Promise<unknown>,
	) {
		if (held.has(name) && ifAvailable) return work(null);
		while (held.has(name)) await held.get(name);
		let release = () => {};
		held.set(
			name,
			new Promise((resolve) => {
				release = resolve;
			}),
		);
		try {
			return await work({});
		} finally {
			held.delete(name);
			release();
		}
	},
};
Object.defineProperty(navigator, "locks", { value: locks });

/** One Core for both tabs. The Server answers a batch as soon as the test lets it. */
const batches: string[][] = [];
let operations: object[] = [];
let answer = () => {};
const listeners = new Set<() => void>();
const runtime = {
	operations: () => ({
		getSnapshot: () => ({
			state: "ready",
			value: { operations, replicaRevision: "1" },
		}),
		subscribe: (listener: () => void) => {
			listeners.add(listener);
			return () => listeners.delete(listener);
		},
	}),
	items: () => ({
		getSnapshot: () => ({
			state: "ready",
			value: {
				items: [],
				vaults: [{ vaultId: "home", vaultType: "personal", role: "owner" }],
				lastUsed: { items: {}, vaults: {} },
				replicaRevision: "1",
			},
		}),
		subscribe: () => () => {},
	}),
	planImportBatch: async ({ count }: { count: number }) => ({
		action: "send",
		reservation: "planned",
		operationId: `import-${batches.length}`,
		itemIds: Array(count).fill("item"),
	}),
	importItems: async ({ items }: { items: { draft: { data: object } }[] }) => {
		const operationId = `import-${batches.length}`;
		batches.push(items.map(({ draft }) => JSON.stringify(draft.data)));
		const sent = {
			operationId,
			kind: "importItems",
			resolution: "pending",
			importedCount: null,
		};
		operations = [...operations, sent];
		answer = () => {
			operations = operations.map((each) =>
				each === sent
					? { ...sent, resolution: "applied", importedCount: items.length }
					: each,
			);
			for (const listener of listeners) listener();
		};
		return {
			operationId,
			itemIds: items.map(() => "item"),
			replicaRevision: "1",
		};
	},
};
const react = await import("@bittery/client-runtime/react");
mock.module("@bittery/client-runtime/react", () => ({
	...react,
	useRuntimeClient: () => runtime,
}));
const vaults = [{ id: "home", name: "Home", writable: true, role: "owner" }];
const vaultById = new Map(vaults.map((vault) => [vault.id, vault]));
mock.module("../items/items-provider", () => ({
	useItems: () => ({ accountId: "account", sortedVaults: vaults, vaultById }),
}));
mock.module("@bittery/i18n/react", () => ({
	useI18n: () => ({ m: {} }),
}));
mock.module("./read-export", () => ({
	readExport: async (file: File) => ({
		hash: await hashOf(await file.text()),
		vaults: [
			{
				id: "source",
				name: "Home",
				items: [
					{
						draft: { category: "login", data: { title: await file.text() } },
						favorite: false,
					},
				],
				shortForm: null,
			},
		],
		itemCount: 1,
		isShared: false,
		warnings: [],
	}),
}));
const { useImport } = await import("./use-import");

beforeEach(() => {
	batches.length = 0;
	operations = [];
	localStorage.clear();
});
afterEach(cleanup);

const settled = () => act(() => new Promise((done) => setTimeout(done, 5)));
const theAnswer = async () => {
	await act(async () => answer());
	await settled();
};

/** A tab in which somebody has chosen this file. */
async function tab(content = "Bakery") {
	const { result } = renderHook(() => useImport());
	await act(() =>
		result.current.read(new File([content], "export.json"), "bitwarden"),
	);
	return {
		at: () => result.current.state,
		start: async () => {
			act(() => result.current.start(false));
			await settled();
		},
		goOn: async () => {
			act(() => result.current.goOn());
			await settled();
		},
	};
}

test("the same file in two tabs comes once, and the second tab says why", async () => {
	const first = await tab();
	const second = await tab();
	await first.start();
	await second.start();
	expect(second.at()).toEqual({ at: "elsewhere" });
	await theAnswer();
	expect(first.at().at).toBe("done");
	expect(second.at()).toEqual({ at: "provider", isOverElsewhere: true });
	expect(batches).toHaveLength(1);
});

test("another file waits, and can be imported afterwards", async () => {
	const first = await tab("Bakery");
	const second = await tab("Cinema");
	await first.start();
	await second.start();
	expect(second.at().at).toBe("elsewhere");
	await theAnswer();
	expect(second.at().at).toBe("found");
	await second.start();
	await theAnswer();
	expect(second.at().at).toBe("done");
	expect(batches).toHaveLength(2);
});

test("an import on hold that another tab has ended does not begin again", async () => {
	const begun = {
		hash: await hashOf("Bakery"),
		total: 1,
		parts: [
			{
				vaultId: "home",
				next: 0,
				underWay: [],
				missing: 0,
				unclear: 0,
				isTidied: false,
				isReady: true,
			},
		],
	};
	localStorage.setItem(
		"bittery_begun_imports_account",
		JSON.stringify([begun]),
	);
	const first = await tab();
	const second = await tab();
	expect(second.at()).toMatchObject({ at: "running", isFromBefore: true });
	await first.goOn();
	await theAnswer();
	expect(first.at().at).toBe("done");
	await second.goOn();
	expect(second.at()).toEqual({ at: "provider", isOverElsewhere: true });
	expect(batches).toHaveLength(1);
});

test("the same file comes again once Core has brought everything that a closed page left to it", async () => {
	const left = (operationId: string) =>
		hashOf("Bakery").then((hash) => ({
			hash,
			total: 1,
			parts: [
				{
					vaultId: "home",
					next: 1,
					underWay: [{ operationId, count: 1 }],
					missing: 0,
					unclear: 0,
					isTidied: false,
					isReady: true,
				},
			],
		}));
	const store = async (operationId: string) =>
		localStorage.setItem(
			"bittery_begun_imports_account",
			JSON.stringify([await left(operationId)]),
		);
	operations = [
		{
			operationId: "sending",
			kind: "importItems",
			resolution: "pending",
			importedCount: null,
		},
	];
	await store("sending");
	expect((await tab()).at()).toMatchObject({
		at: "running",
		progress: { done: 0 },
	});
	await store("long there");
	const later = await tab();
	expect(later.at().at).toBe("found");
	await later.start();
	expect(batches).toHaveLength(1);
});

test("whoever comes back sees what Core has brought meanwhile", async () => {
	const begun = {
		hash: await hashOf("Bakery"),
		total: 1,
		parts: [
			{
				vaultId: "home",
				next: 0,
				underWay: [],
				missing: 0,
				unclear: 0,
				isTidied: false,
				isReady: true,
			},
		],
	};
	const batches = [
		{ operationId: "there", count: 200 },
		{ operationId: "forgotten", count: 200 },
		{ operationId: "sending", count: 50 },
		{ operationId: "at the Server", count: 30 },
		{ operationId: "refused", count: 5 },
	];
	const [part] = begun.parts;
	const left = { ...begun, parts: [{ ...part, next: 485, underWay: batches }] };
	const answers = [
		{ operationId: "there", resolution: "applied" },
		{ operationId: "sending", resolution: "pending", importedCount: null },
		{ operationId: "at the Server", resolution: "pending", importedCount: 30 },
		{ operationId: "refused", resolution: "rejected" },
	] as OperationProjection[];
	const { arrivedOf, withArrived } = await import("./import-memory");
	const [now] = left.parts;
	expect(arrivedOf(withArrived(now as unknown as PartMark, answers))).toBe(430);
});

test("what was on its way when the page closed is not taken for a file that came in between", async () => {
	const begun = {
		hash: await hashOf("Bakery"),
		total: 1,
		parts: [
			{
				vaultId: "home",
				next: 0,
				underWay: [],
				missing: 0,
				unclear: 0,
				isTidied: false,
				isReady: true,
			},
		],
		sent: { part: 0, count: 1, reservation: "earlier" },
	};
	localStorage.setItem(
		"bittery_begun_imports_account",
		JSON.stringify([begun]),
	);
	const other = await tab("Cinema");
	await other.start();
	await theAnswer();
	expect(other.at().at).toBe("done");

	const first = await tab("Bakery");
	await first.goOn();
	await theAnswer();
	expect(first.at()).toMatchObject({
		at: "done",
		report: { importedCount: 1, unclear: [] },
	});
	expect(batches).toEqual([['{"title":"Cinema"}'], ['{"title":"Bakery"}']]);
});

async function hashOf(content: string) {
	return `file-${content}`;
}

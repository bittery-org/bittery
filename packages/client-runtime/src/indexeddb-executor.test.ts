import { afterEach, beforeEach, expect, test } from "bun:test";
import { IDBFactory, IDBKeyRange, IDBObjectStore } from "fake-indexeddb";
import adapterCases from "../replica-adapter-cases.json";
import {
	IndexedDbReplicaExecutor,
	openReplicaDatabase,
	REPLICA_DATABASE,
	REPLICA_DATABASE_VERSION,
} from "./indexeddb-executor.ts";

const realPut = IDBObjectStore.prototype.put;

function emptyBrowser() {
	const give = (name: string, value: unknown) =>
		Object.defineProperty(globalThis, name, { value, configurable: true });
	give("indexedDB", new IDBFactory());
	give("IDBKeyRange", IDBKeyRange);
}
beforeEach(emptyBrowser);
afterEach(() => {
	IDBObjectStore.prototype.put = realPut;
	Reflect.deleteProperty(globalThis, "indexedDB");
	Reflect.deleteProperty(globalThis, "IDBKeyRange");
});

async function invoke(request: unknown) {
	const response = await new IndexedDbReplicaExecutor().invoke(
		JSON.stringify(request),
	);
	return sorted(JSON.parse(response));
}

function sorted<T extends { rows?: unknown[] }>(response: T): T {
	const compare = (a: unknown, b: unknown) =>
		JSON.stringify(a) < JSON.stringify(b) ? -1 : 1;
	return response.rows
		? { ...response, rows: response.rows.toSorted(compare) }
		: response;
}

const load = { type: "load", accountId: "a" };
const head = (mark: string) => ({ mark, payload: "head" });
const row = (id: string, payload: string) => ({ kind: "item", id, payload });
const commit = (
	expectedMark: string | null,
	mark: string,
	rows: ReturnType<typeof row>[],
) => ({
	type: "commit",
	commit: {
		accountId: "a",
		expectedMark,
		head: head(mark),
		put: rows,
		delete: [],
	},
});

type Case = {
	name: string;
	steps: { request: unknown; response: { rows?: unknown[] } }[];
};

// The Rust adapters run the same cases.
for (const { name, steps } of adapterCases.cases as Case[]) {
	test(`IndexedDB: ${name}`, async () => {
		for (const { request, response } of steps)
			expect(await invoke(request)).toEqual(sorted(response));
	});
}

test("a write that fails halfway leaves everything as it was", async () => {
	await invoke(commit(null, "1", [row("kept", "old")]));
	for (const failing of [1, 2, 3]) {
		let writes = 0;
		IDBObjectStore.prototype.put = function (...value) {
			writes += 1;
			if (writes === failing) throw new Error("the disk is full");
			return realPut.apply(this, value);
		};
		const change = commit("1", "2", [row("kept", "new"), row("more", "new")]);
		await expect(invoke(change)).rejects.toThrow("the disk is full");
		expect(await invoke(load)).toEqual({
			type: "loaded",
			head: head("1"),
			rows: [row("kept", "old")],
		});
	}
});

test("a commit is on the disk before it is answered", async () => {
	const database = await openReplicaDatabase();
	const open = Object.getPrototypeOf(database).transaction;
	const options: unknown[] = [];
	Object.getPrototypeOf(database).transaction = function (
		...parameters: unknown[]
	) {
		if (parameters[1] === "readwrite") options.push(parameters[2]);
		return open.apply(this, parameters);
	};
	try {
		await invoke(commit(null, "1", []));
	} finally {
		Object.getPrototypeOf(database).transaction = open;
		database.close();
	}
	expect(options).toEqual([{ durability: "strict" }]);
});

test("Core sees a damaged row", async () => {
	await invoke(commit(null, "1", []));
	const database = await openReplicaDatabase();
	const transaction = database.transaction("rows", "readwrite");
	const damaged = { accountId: "a", kind: "item", id: "i", payload: 7 };
	transaction.objectStore("rows").put(damaged);
	await new Promise((resolve) => {
		transaction.oncomplete = resolve;
	});
	database.close();

	expect((await invoke(load)).rows).toEqual([row("i", "")]);
});

test("a database of another version or shape is refused and not changed", async () => {
	for (const version of [
		REPLICA_DATABASE_VERSION - 1,
		REPLICA_DATABASE_VERSION,
		REPLICA_DATABASE_VERSION + 1,
	]) {
		emptyBrowser();
		const open = () =>
			new Promise<IDBDatabase>((resolve, reject) => {
				const request = indexedDB.open(REPLICA_DATABASE, version);
				request.onupgradeneeded = () =>
					request.result.createObjectStore("notes");
				request.onsuccess = () => resolve(request.result);
				request.onerror = () => reject(request.error);
			});
		(await open()).close();

		await expect(invoke(load)).rejects.toMatchObject({
			code: "STORAGE_UNAVAILABLE",
			reason: "unsupported_version",
		});

		const unchanged = await open();
		expect([...unchanged.objectStoreNames]).toEqual(["notes"]);
		unchanged.close();
	}
});

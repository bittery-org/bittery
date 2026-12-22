import { afterEach, beforeEach, expect, test } from "bun:test";
import { IDBFactory } from "fake-indexeddb";
import { openAttachmentArtifactDatabase } from "./indexeddb-attachment-artifact-executor-internal";
import { IndexedDbReplicaExecutor } from "./indexeddb-executor.ts";
import { openReplicaDatabase } from "./indexeddb-executor-internal";
import { openVaultImageArtifactDatabase } from "./indexeddb-vault-image-artifact-executor";
import { createTestIndexedDbReplicaExecutor } from "./testing/index.ts";

const databaseName = "bittery_replica";
const currentReplicaVersion = 10;
let factory: IDBFactory;
function installFactory() {
	factory = new IDBFactory();
	Object.defineProperty(globalThis, "indexedDB", {
		configurable: true,
		value: factory,
	});
}
beforeEach(installFactory);
afterEach(() => {
	Reflect.deleteProperty(globalThis, "indexedDB");
});

function result<T>(request: IDBRequest<T>): Promise<T> {
	return new Promise((resolve, reject) => {
		request.onsuccess = () => resolve(request.result);
		request.onerror = () => reject(request.error);
	});
}
function done(transaction: IDBTransaction): Promise<void> {
	return new Promise((resolve, reject) => {
		transaction.oncomplete = () => resolve();
		transaction.onabort = () => reject(transaction.error);
	});
}

/** A database this build did not create: one keyed store and one retained opaque row. */
async function foreign(name: string, version: number): Promise<IDBDatabase> {
	const request = factory.open(name, version);
	request.onupgradeneeded = () => {
		request.result
			.createObjectStore("heads", { keyPath: "accountId" })
			.createIndex("retained", "accountId");
	};
	const database = await result(request);
	const transaction = database.transaction("heads", "readwrite");
	transaction.objectStore("heads").put(retainedRow);
	await done(transaction);
	return database;
}
const retainedRow = {
	accountId: "account-a",
	bytes: new Uint8Array([0, 255, 3]),
};

async function expectForeignUnchanged(name: string, version: number) {
	const database = await result(factory.open(name, version));
	expect(database.version).toBe(version);
	expect([...database.objectStoreNames]).toEqual(["heads"]);
	const store = database.transaction("heads", "readonly").objectStore("heads");
	expect([...store.indexNames]).toEqual(["retained"]);
	expect(await result(store.getAll())).toEqual([retainedRow]);
	database.close();
}
const load = JSON.stringify({ type: "load", accountId: "account-a" });

test("a blocked open reports storage unavailable and waits for explicit retry", async () => {
	const competing = await foreign(databaseName, 6);
	const executor = new IndexedDbReplicaExecutor();
	const outcome = await Promise.race([
		executor.invoke(load).catch((error) => error),
		new Promise((resolve) => setTimeout(() => resolve("hung"), 200)),
	]);
	expect(outcome).toMatchObject({
		code: "STORAGE_UNAVAILABLE",
		reason: "blocked",
	});
	competing.close();
	// The abandoned open request must abort, not quietly change the database after rejection.
	await expectForeignUnchanged(databaseName, 6);
	await expect(executor.invoke(load)).rejects.toMatchObject({
		code: "STORAGE_UNAVAILABLE",
		reason: "unsupported_version",
	});
	await expectForeignUnchanged(databaseName, 6);
});

for (const [name, current, open] of [
	["replica", currentReplicaVersion, openReplicaDatabase],
	["attachment", 3, openAttachmentArtifactDatabase],
	["image", 3, openVaultImageArtifactDatabase],
] as const) {
	test(`${name} refuses every other database version without changing it`, async () => {
		for (const version of [1, current - 1, current + 1, 99]) {
			installFactory();
			(await foreign(name, version)).close();
			await expect(open(name)).rejects.toMatchObject({
				code: "STORAGE_UNAVAILABLE",
				reason: "unsupported_version",
			});
			await expectForeignUnchanged(name, version);
		}
	});

	test(`${name} refuses an unknown shape under its current version without changing it`, async () => {
		(await foreign(name, current)).close();
		await expect(open(name)).rejects.toMatchObject({
			code: "STORAGE_UNAVAILABLE",
			reason: "unsupported_version",
		});
		await expectForeignUnchanged(name, current);
	});

	test(`${name} creates its complete current schema once and reopens it`, async () => {
		const created = await open(name);
		expect(created.version).toBe(current);
		const stores = [...created.objectStoreNames];
		created.close();
		const reopened = await open(name);
		expect([...reopened.objectStoreNames]).toEqual(stores);
		reopened.close();
	});
}

test("the current replica layout refuses extra indexes without changing stored rows", async () => {
	for (const [store, index] of [
		["operations", "unexpected"],
		["heads", "by_account"],
	] as const) {
		installFactory();
		const current = await openReplicaDatabase("shape");
		const stores = [...current.objectStoreNames].map((name) => {
			const object = current.transaction(name, "readonly").objectStore(name);
			return {
				name,
				keyPath: object.keyPath,
				indexes: [...object.indexNames].map(
					(key) => [key, object.index(key).keyPath] as const,
				),
			};
		});
		current.close();
		const request = factory.open("malformed", currentReplicaVersion);
		request.onupgradeneeded = () => {
			for (const { name, keyPath, indexes } of stores) {
				const object = request.result.createObjectStore(name, { keyPath });
				for (const [key, path] of indexes) object.createIndex(key, path);
				if (name === store) object.createIndex(index, "accountId");
			}
		};
		const malformed = await result(request);
		const row = {
			accountId: "account-a",
			recordId: "retained",
			payloadJson: '{ "retained": [2,1] }',
		};
		const seed = malformed.transaction(store, "readwrite");
		seed.objectStore(store).put(row);
		await done(seed);
		malformed.close();

		await expect(openReplicaDatabase("malformed")).rejects.toMatchObject({
			code: "STORAGE_UNAVAILABLE",
			reason: "unavailable",
		});
		const retained = await result(factory.open("malformed"));
		expect(retained.version).toBe(currentReplicaVersion);
		const read = retained.transaction(store, "readonly").objectStore(store);
		expect([...read.indexNames]).toContain(index);
		expect(await result(read.getAll())).toEqual([row]);
		retained.close();
	}
});

test("every schema creation failure leaves no partially created database", async () => {
	// One heads store, twelve record stores and their Account indexes, plus recovery input.
	for (let boundary = 1; boundary <= 27; boundary += 1) {
		installFactory();
		const executor = createTestIndexedDbReplicaExecutor({
			failAfterSchemaWrite: boundary,
		});
		await expect(executor.invoke(load)).rejects.toMatchObject({
			code: "STORAGE_UNAVAILABLE",
			reason: "upgrade_failed",
		});
		expect(await factory.databases()).toEqual([]);
		expect(
			JSON.parse(await new IndexedDbReplicaExecutor().invoke(load)),
		).toEqual({ type: "loaded", head: null, rows: [] });
	}
});

test("an open connection closes on versionchange so another context can upgrade", async () => {
	const open = factory.open.bind(factory);
	let upgrade: Promise<IDBDatabase> | undefined;
	let versionChanges = 0;
	factory.open = (name, version) => {
		const request = open(name, version);
		request.addEventListener(
			"success",
			() => {
				request.result.addEventListener("versionchange", () => {
					versionChanges += 1;
				});
				upgrade = result(open(name, request.result.version + 1));
			},
			{ once: true },
		);
		return request;
	};
	// A transaction already admitted may finish. The connection must stop admitting new work.
	await new IndexedDbReplicaExecutor().invoke(load).catch(() => undefined);
	const upgraded = await upgrade;
	expect(versionChanges).toBe(1);
	expect(upgraded?.version).toBe(currentReplicaVersion + 1);
	upgraded?.close();
});

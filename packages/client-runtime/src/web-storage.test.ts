import { afterEach, beforeEach, expect, test } from "bun:test";
import { IDBFactory } from "fake-indexeddb";
import { WebStorage } from "./web-storage";

const originalNavigator = Object.getOwnPropertyDescriptor(
	globalThis,
	"navigator",
);
let held: string[];
beforeEach(() => {
	held = [];
	Object.defineProperty(globalThis, "indexedDB", {
		configurable: true,
		value: new IDBFactory(),
	});
	const request = async (
		_name: string,
		{ mode = "exclusive" }: LockOptions,
		callback: (lock: Lock | null) => Promise<void>,
	) => {
		if (held.includes("exclusive") || (mode === "exclusive" && held.length > 0))
			return callback(null);
		held.push(mode);
		try {
			await callback({ mode } as Lock);
		} finally {
			held.splice(held.indexOf(mode), 1);
		}
	};
	Object.defineProperty(globalThis, "navigator", {
		configurable: true,
		value: { locks: { request } },
	});
});
afterEach(() => {
	if (originalNavigator)
		Object.defineProperty(globalThis, "navigator", originalNavigator);
});

const tab = () => new WebStorage(async () => {});

async function foreignDatabase(name: string): Promise<void> {
	const request = indexedDB.open(name, 99);
	await new Promise<void>((resolve, reject) => {
		request.onupgradeneeded = () => request.result.createObjectStore("old");
		request.onsuccess = () => resolve();
		request.onerror = () => reject(request.error);
	});
	request.result.close();
}

for (const name of [
	"bittery_replica",
	"bittery_attachment_artifacts",
	"bittery-vault-image-artifacts",
])
	test(`an unreadable ${name} stops the start and a reset replaces it`, async () => {
		await foreignDatabase(name);
		const storage = tab();
		await expect(storage.open()).rejects.toMatchObject({
			code: "STORAGE_UNAVAILABLE",
		});
		await storage.claim();
		await storage.recreate();
		expect(await indexedDB.databases()).toEqual([]);
		await storage.open();
		expect(held).toEqual(["shared"]);
		await storage.close();
		expect(held).toEqual([]);
	});

test("a reset waits for every other tab and keeps new ones out", async () => {
	const other = tab();
	const storage = tab();
	await other.open();
	await expect(storage.claim()).rejects.toMatchObject({
		code: "STORAGE_UNAVAILABLE",
		reason: "blocked",
	});
	await other.close();
	await storage.claim();
	await expect(other.open()).rejects.toMatchObject({ reason: "blocked" });
	await storage.open();
	await other.open();
	expect(held).toEqual(["shared", "shared"]);
});

test("a database that is still open elsewhere is not reported as deleted", async () => {
	const storage = tab();
	await storage.open();
	const request = indexedDB.open("bittery_replica");
	await new Promise((resolve) => {
		request.onsuccess = resolve;
	});
	await storage.claim();
	await expect(storage.recreate()).rejects.toMatchObject({ reason: "blocked" });
	request.result.close();
});

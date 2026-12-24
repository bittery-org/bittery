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

const tab = () => new WebStorage();

async function foreignDatabase(name: string): Promise<void> {
	const request = indexedDB.open(name, 99);
	await new Promise<void>((resolve, reject) => {
		request.onupgradeneeded = () => request.result.createObjectStore("old");
		request.onsuccess = () => resolve();
		request.onerror = () => reject(request.error);
	});
	request.result.close();
}

test("an unreadable database stops the start and a reset replaces it", async () => {
	await foreignDatabase("bittery_replica");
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

/** The browser's locks as far as a turn uses them: a queue, giving up, and taking over. */
function turns() {
	let holder: { end: (reason?: unknown) => void } | undefined;
	const waiting: (() => void)[] = [];
	const grant = (callback: () => Promise<void>) =>
		new Promise<void>((resolve, reject) => {
			const mine = { end: (reason?: unknown) => reject(reason) };
			holder = mine;
			void callback().then(() => {
				resolve();
				if (holder !== mine) return;
				holder = undefined;
				waiting.shift()?.();
			});
		});
	return (
		_name: string,
		{ signal, steal }: LockOptions,
		callback: () => Promise<void>,
	): Promise<void> => {
		if (steal) holder?.end(new DOMException("stolen", "AbortError"));
		if (steal || holder === undefined) return grant(callback);
		return new Promise((resolve, reject) => {
			const start = () => void grant(callback).then(resolve, reject);
			waiting.push(start);
			signal?.addEventListener("abort", () => {
				waiting.splice(waiting.indexOf(start), 1);
				reject(signal.reason);
			});
		});
	};
}

test("one tab at a time has the turn, and one that sleeps loses it once and for all", async () => {
	Object.defineProperty(globalThis, "navigator", {
		configurable: true,
		value: { locks: { request: turns() } },
	});
	const [first, second] = [new WebStorage(20), new WebStorage(20)];
	const end = await first.turn("account");
	const next = second.turn("account");
	end?.();
	(await next)?.();

	// The first tab falls asleep and never ends its turn.
	expect(await first.turn("account")).toBeDefined();
	const taken = await second.turn("account");
	expect(taken).toBeDefined();
	taken?.();
	const startedAt = performance.now();
	(await second.turn("account"))?.();
	expect(performance.now() - startedAt).toBeLessThan(20);
});

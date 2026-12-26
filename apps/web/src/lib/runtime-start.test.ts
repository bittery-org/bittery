import { afterEach, beforeEach, expect, mock, test } from "bun:test";

/**
 * `./runtime` as a browser loads it. Each test gets the module anew, because it starts at most once.
 */
const workers: string[] = [];
let load = 0;
const globals = ["window", "document", "addEventListener", "Worker"] as const;
const before = globals.map((name) =>
	Object.getOwnPropertyDescriptor(globalThis, name),
);

function browser(localStorage: () => Storage) {
	const listen = () => {};
	const window = Object.defineProperty(
		{ addEventListener: listen },
		"localStorage",
		{
			get: localStorage,
		},
	);
	const define = (name: string, value: unknown) =>
		Object.defineProperty(globalThis, name, { configurable: true, value });
	define("window", window);
	define("document", { addEventListener: listen });
	define("addEventListener", listen);
	define(
		"Worker",
		class {
			constructor(_url: URL, { name }: { name: string }) {
				workers.push(name);
			}
			postMessage() {}
			terminate() {}
		},
	);
	return import(`./runtime?load=${load++}`) as Promise<
		typeof import("./runtime")
	>;
}

function memoryStorage() {
	const values = new Map<string, string>();
	return {
		values,
		storage: {
			getItem: (key: string) => values.get(key) ?? null,
			setItem: (key: string, value: string) => void values.set(key, value),
			removeItem: (key: string) => void values.delete(key),
		} as unknown as Storage,
	};
}

beforeEach(() => {
	workers.length = 0;
});
afterEach(() => {
	mock.restore();
	globals.forEach((name, index) => {
		const descriptor = before[index];
		if (descriptor) Object.defineProperty(globalThis, name, descriptor);
		else Reflect.deleteProperty(globalThis, name);
	});
});

const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

test("loading the page starts nothing and stores nothing, and the start happens once", async () => {
	const { values, storage } = memoryStorage();
	const { startRuntime } = await browser(() => storage);
	await settle();
	expect(workers).toEqual([]);
	expect(values.size).toBe(0);

	startRuntime();
	startRuntime();
	await settle();
	expect(workers).toHaveLength(1);
	expect([...values.keys()]).toEqual(["bittery_browser_id"]);
	expect(workers[0]).toContain([...values.values()][0] as string);
});

test("a browser keeps its id, so the Server shows it as one Device", async () => {
	const { storage } = memoryStorage();
	for (let tab = 0; tab < 2; tab += 1) {
		const { startRuntime } = await browser(() => storage);
		startRuntime();
		await settle();
	}
	expect(workers).toHaveLength(2);
	expect(workers[0]).toBe(workers[1] as string);
});

test("a browser that forbids storage still loads the page", async () => {
	const { startRuntime } = await browser(() => {
		throw new DOMException("denied", "SecurityError");
	});
	startRuntime();
	await settle();
	expect(workers).toHaveLength(1);
});

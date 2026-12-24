import { beforeEach, expect, test } from "bun:test";
import {
	accountsWithTheirWork,
	type BegunImport,
	begunImports,
	forgetImport,
	forgetImportsExceptOf,
	hashOf,
	rememberImport,
} from "./import-memory";

const device = new Map<string, string>();
beforeEach(() => {
	device.clear();
	globalThis.localStorage = new Proxy(
		{
			getItem: (key: string) => device.get(key) ?? null,
			setItem: (key: string, value: string) => void device.set(key, value),
			removeItem: (key: string) => void device.delete(key),
		},
		{
			ownKeys: () => [...device.keys()],
			getOwnPropertyDescriptor: () => ({
				enumerable: true,
				configurable: true,
			}),
		},
	) as unknown as Storage;
});

const begun = (hash: string, next = 0): BegunImport => ({
	hash,
	total: 9,
	parts: [{ vaultId: null, next, missing: 0, isTidied: false, isReady: false }],
});

test("the last word about a file counts, until its import is done", () => {
	rememberImport("lena", begun("a"));
	rememberImport("lena", begun("b"));
	rememberImport("lena", begun("a", 5));
	expect(begunImports("lena")).toEqual([begun("b"), begun("a", 5)]);
	expect(begunImports("oskar")).toEqual([]);
	forgetImport("lena", "a");
	forgetImport("lena", "b");
	expect(device.size).toBe(0);
});

test("it goes when the Account leaves the Device, and nothing else does", () => {
	device.set("bittery_sorting_list", "name");
	rememberImport("lena", begun("a"));
	rememberImport("oskar", begun("a"));
	forgetImportsExceptOf(["oskar"]);
	expect(begunImports("lena")).toEqual([]);
	expect(begunImports("oskar")).toHaveLength(1);
	forgetImportsExceptOf([]);
	expect([...device.keys()]).toEqual(["bittery_sorting_list"]);
});

test("it goes with a Sign out, because Core has not kept the rest", () => {
	rememberImport("lena", begun("a", 5));
	rememberImport("oskar", begun("a", 5));
	forgetImportsExceptOf(
		accountsWithTheirWork([
			{ accountId: "lena", access: "signedOut" },
			{ accountId: "oskar", access: "locked" },
		]),
	);
	expect(begunImports("lena")).toEqual([]);
	expect(begunImports("oskar")).toHaveLength(1);
});

test("a file is known by what is in it, not by its name", async () => {
	const hash = await hashOf(new File(["one"], "a.csv"));
	expect(hash).toHaveLength(64);
	expect(await hashOf(new File(["one"], "b.csv"))).toBe(hash);
	expect(await hashOf(new File(["two"], "a.csv"))).not.toBe(hash);
});

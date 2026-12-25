import { beforeEach, expect, test } from "bun:test";
import {
	AccountNotes,
	accountsWithTheirWork,
	forgetNotesExceptOf,
} from "./account-notes";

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

const names = new AccountNotes<string>("names");
const ids = new AccountNotes<string>("ids");

test("each Account has its own notes, and the same list until one changes", () => {
	names.write("lena", ["a"]);
	expect(names.of("lena")).toBe(names.of("lena"));
	expect([names.of("oskar"), ids.of("lena"), names.of(null)]).toEqual([
		[],
		[],
		[],
	]);
	names.write("lena", []);
	expect(device.size).toBe(0);
});

test("all notes go with a Sign out or with the Account, and nothing else does", () => {
	device.set("bittery_sorting_list", "name");
	for (const accountId of ["lena", "mila", "oskar"]) {
		names.write(accountId, ["a"]);
		ids.write(accountId, ["b"]);
	}
	forgetNotesExceptOf(
		accountsWithTheirWork([
			{ accountId: "lena", access: "signedOut" },
			{ accountId: "oskar", access: "locked" },
		]),
	);
	expect([...device.keys()]).toEqual([
		"bittery_sorting_list",
		"bittery_names_oskar",
		"bittery_ids_oskar",
	]);
	expect(names.of("lena")).toEqual([]);
	expect(ids.of("oskar")).toEqual(["b"]);
});

test("a browser without storage keeps them until the page is loaded again", () => {
	globalThis.localStorage = undefined as unknown as Storage;
	names.write("lena", ["a"]);
	expect(names.of("lena")).toEqual(["a"]);
	forgetNotesExceptOf([]);
	expect(names.of("lena")).toEqual([]);
});

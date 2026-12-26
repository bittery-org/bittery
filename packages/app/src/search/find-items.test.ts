import { expect, test } from "bun:test";
import type { Item } from "../items/items-provider";
import { ItemSearch, readShortForm } from "./find-items";

let made = 0;
const item = (title: string, more: Partial<Item> = {}) =>
	({
		id: `item-${made++}`,
		vaultId: "Privat",
		category: "login",
		title,
		tags: [],
		favorite: false,
		...more,
	}) as unknown as Item;

const search = (...items: Item[]) =>
	new ItemSearch(items, {
		usedAt: ({ lastUsedAt }) => lastUsedAt ?? null,
		vaultName: (each) => each.vaultId,
	});
const titles = (query: string, ...items: Item[]) =>
	search(...items)
		.find(query)
		.map((hit) => hit.item.title);

test("a name that begins with it comes before a word in the name, and both before a user name", () => {
	expect(
		titles(
			"net",
			item("Router", { username: "net@brandt.example" }),
			item("Mein Netz"),
			item("Netflix"),
		),
	).toEqual(["Netflix", "Mein Netz", "Router"]);
});

test("accents, capitals and the order of the words do not matter", () => {
	const hotel = item("Hôtel Seeblick", { username: "lena" });
	expect(titles("HOTEL", hotel)).toEqual(["Hôtel Seeblick"]);
	expect(titles("lena see", hotel)).toEqual(["Hôtel Seeblick"]);
	expect(titles("lena berg", hotel)).toEqual([]);
});

test("the name of the Vault finds what lies in it", () => {
	expect(
		titles("familie", item("Netflix", { vaultId: "Familie" }), item("GitHub")),
	).toEqual(["Netflix"]);
});

test("of two that fit equally well the one that was used last comes first", () => {
	expect(
		titles(
			"word",
			item("WordPress A"),
			item("WordPress B", { lastUsedAt: "2026-01-02" }),
		),
	).toEqual(["WordPress B", "WordPress A"]);
});

test("a hit in the notes of a login shows the place, and longer numbers in it as dots", () => {
	const notes = search(
		item("Alarmanlage", {
			notes: "Der Code lautet 4711 für den Techniker im Haus",
		}),
	);
	const [hit] = notes.find("techniker");
	const reason = hit && notes.reasonOf(hit, "techniker");
	expect(reason?.found).toBe("Techniker");
	expect(`${reason?.before}${reason?.after}`).not.toContain("4711");
});

test("a secure note is found by what is in it, and nothing of that is shown", () => {
	const notes = search(
		item("Alarmanlage", {
			category: "secure-note",
			note: "Der Code lautet 4711 für den Techniker im Haus",
		}),
	);
	const [hit] = notes.find("techniker");
	expect(hit?.item.title).toBe("Alarmanlage");
	expect(hit && notes.reasonOf(hit, "techniker")).toBeUndefined();
});

test("a password is never searched, whether it is a field of its own or not", () => {
	const secret = item("Bank", {
		password: "geheimnis",
		customFields: [{ label: "PIN", value: "geheimnis", type: "password" }],
	} as Partial<Item>);
	expect(titles("geheimnis", secret)).toEqual([]);
});

test("a slip of the finger still leads to the name", () => {
	const found = search(item("Netflix"), item("GitHub"), item("Spotify"));
	expect(found.near("netflux").map(({ title }) => title)).toEqual(["Netflix"]);
	expect(found.near("qqqq")).toEqual([]);
	expect(found.near("ne")).toEqual([]);
});

test("the short form of a Vault finds what lies in it, alone and with another word", () => {
	const vaults = [
		{ id: "lindenhof", shortForm: "AB" },
		{ id: "privat", shortForm: null },
	];
	const items = search(
		item("Basic Auth", { vaultId: "lindenhof" }),
		item("Hosting", { vaultId: "lindenhof" }),
		item("Basic Fit", { vaultId: "privat" }),
	);
	const find = (query: string) => {
		const { vaultIds, rest } = readShortForm(query, vaults);
		return items.find(rest, vaultIds).map((hit) => hit.item.title);
	};
	expect(find("ab")).toEqual(["Basic Auth", "Hosting"]);
	expect(find("ab basic")).toEqual(["Basic Auth"]);
	expect(find("basic AB")).toEqual(["Basic Auth"]);
	// Half a short form is a word like any other.
	expect(readShortForm("a basic", vaults)).toEqual({
		vaultIds: new Set(),
		rest: "a basic",
	});
});

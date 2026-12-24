import { expect, test } from "bun:test";
import type { Item } from "../items/items-provider";
import { ItemSearch } from "./find-items";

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
		vaultName: (each) => each.vaultId,
		kindName: () => "Login",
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

test("a hit in a note shows the place, and longer numbers in it as dots", () => {
	const [hit] = search(
		item("Alarmanlage", {
			category: "secure-note",
			note: "Der Code lautet 4711 für den Techniker im Haus",
		}),
	).find("techniker");
	expect(hit?.reason?.found).toBe("Techniker");
	expect(`${hit?.reason?.before}${hit?.reason?.after}`).not.toContain("4711");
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

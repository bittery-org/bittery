import { expect, test } from "bun:test";
import type { Item } from "../items/items-provider";
import { alike, reportPasswords } from "./password-report";

const login = (title: string, password: string, tags: string[] = []) =>
	({ id: title, title, password, tags, category: "login" }) as unknown as Item;
const report = (items: Item[], ...weak: string[]) => {
	const { groups, ...numbers } = reportPasswords(items, (password) =>
		weak.includes(password),
	);
	return {
		...numbers,
		groups: groups.map(({ problem, items }) => [
			problem,
			items.map(({ title }) => title),
		]),
	};
};

test("Items with one password stand together, and the last of them may keep it", () => {
	expect(
		report([login("OTTO", "a"), login("Strava", "b"), login("NAS", "a")]),
	).toEqual({ total: 3, toDo: 1, groups: [["reused", ["NAS", "OTTO"]]] });
});

test("whoever shares a password that is easy to guess has to change all of them", () => {
	expect(report([login("One", "a"), login("Two", "a")], "a").toDo).toBe(2);
});

test("what opens more than itself comes first", () => {
	expect(
		report(
			[
				login("Forum", "x"),
				login("Blog", "x"),
				login("Zalando", "weak"),
				login("PayPal", "weaker"),
				login("GitHub", "y"),
				login("Notes", "y"),
			],
			"weak",
			"weaker",
		).groups,
	).toEqual([
		["reused", ["GitHub", "Notes"]],
		["reused", ["Blog", "Forum"]],
		["weak", ["PayPal", "Zalando"]],
	]);
});

test("a tag says as much as a name", () => {
	expect(
		report([login("A", "x"), login("Sparkasse", "x", ["Bank"])]).groups,
	).toEqual([["reused", ["Sparkasse", "A"]]]);
});

test("only a login with a password counts", () => {
	const note = { ...login("Note", "a"), category: "secure-note" } as Item;
	const items = [login("One", "a"), login("Empty", ""), note];
	expect(report(items)).toEqual({ total: 1, toDo: 0, groups: [] });
	expect(alike(items[0] as Item, items)).toEqual([]);
});

test("a leaked password comes before everything else, and only there", () => {
	const leaked = (title: string, password: string) =>
		({ ...login(title, password), leak: "leaked" }) as Item;
	expect(
		report(
			[
				login("NAS", "a"),
				login("OTTO", "a"),
				leaked("Forum", "b"),
				leaked("PayPal", "b"),
			],
			"b",
		),
	).toEqual({
		total: 4,
		toDo: 3,
		groups: [
			["leaked", ["PayPal", "Forum"]],
			["reused", ["NAS", "OTTO"]],
		],
	});
});

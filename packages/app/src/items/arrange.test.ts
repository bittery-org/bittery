import { expect, test } from "bun:test";
import { arrange, letterOf, type Sorting } from "./arrange";
import type { Item } from "./items-provider";
import { tagColor } from "./tags";

const item = (title: string, vaultId = "a", updatedAt = "2026-01-01") =>
	({ title, vaultId, updatedAt, lastUsedAt: null }) as Item;
const used = (title: string, lastUsedAt: string, vaultId = "a") => ({
	...item(title, vaultId),
	lastUsedAt,
});
const arranged = (items: Item[], sorting: Sorting) => {
	const { groups, hasHeadings, usedVaults } = arrange(items, {
		sorting,
		vaultIds: ["b", "a"],
		usedAt: ({ lastUsedAt }) => lastUsedAt,
		changedAt: ({ updatedAt }) => updatedAt,
		neverWord: "never",
		timeWord: (moment) => moment.slice(0, 7),
	});
	return {
		hasHeadings,
		...(usedVaults > 0 && { usedVaults }),
		groups: groups.map(({ key, items }) => [key, items.map((i) => i.title)]),
	};
};

test("Vaults stand in their own order, the names in them by the alphabet", () => {
	expect(
		arranged([item("Zoo"), item("Äpfel"), item("Bank", "b")], "vault"),
	).toEqual({
		hasHeadings: true,
		groups: [
			["b", ["Bank"]],
			["a", ["Äpfel", "Zoo"]],
		],
	});
});

test("a short list by name is one group without headings, and numbers count as numbers", () => {
	expect(arranged([item("Server 10"), item("Server 9")], "name")).toEqual({
		hasHeadings: false,
		groups: [["", ["Server 9", "Server 10"]]],
	});
});

test("many of each letter get headings, and what is no letter stands under #", () => {
	const names = ["1&1", "2FA", "3sat", "Äpfel", "Airbnb", "Audible"];
	expect(
		arranged(
			names.map((name) => item(name)),
			"name",
		).groups,
	).toEqual([
		["#", ["1&1", "2FA", "3sat"]],
		["A", ["Airbnb", "Äpfel", "Audible"]],
	]);
});

test("every script has its own letters and its own place", () => {
	const names = [
		"Яндекс",
		"Ёлка",
		"Ægir",
		"淘宝",
		"Ελλάδα",
		"Еда",
		"أحمد",
		"Elm",
	];
	const { groups } = arranged(
		names.map((name) => item(name)),
		"name",
	);
	expect(groups).toEqual([
		["", ["Ægir", "Elm", "Ελλάδα", "Еда", "Ёлка", "Яндекс", "أحمد", "淘宝"]],
	]);
	expect(names.map((name) => letterOf(item(name)))).toEqual([..."ЯЕA淘ΕЕاE"]);
});

test("what was changed last stands on top, under its time", () => {
	const dates = ["2026-01-03", "2026-02-01", "2026-01-09", "2025-01-01"];
	const items = [...dates, "2026-02-04"].map((date) => item(date, "a", date));
	expect(arranged(items, "changed").groups).toEqual([
		["2026-02", ["2026-02-04", "2026-02-01"]],
		["2026-01", ["2026-01-09", "2026-01-03"]],
		["2025-01", ["2025-01-01"]],
	]);
});

test("what was used last stands on top, what never was at the end by its name", () => {
	expect(
		arranged(
			[
				item("Zoo"),
				used("Old", "2026-01-02"),
				item("Bank"),
				used("New", "2026-02-02"),
			],
			"used",
		).groups,
	).toEqual([["", ["New", "Old", "Bank", "Zoo"]]]);
	const many = ["2026-02-01", "2026-02-02", "2026-02-03"].map((day) =>
		used(day, day),
	);
	expect(
		arranged([...many, item("Zoo"), item("Bank"), item("Car")], "used").groups,
	).toEqual([
		["2026-02", ["2026-02-03", "2026-02-02", "2026-02-01"]],
		["never", ["Bank", "Car", "Zoo"]],
	]);
});

test("a Vault in which something was used comes before the others", () => {
	expect(
		arranged(
			[item("Bank", "b"), used("Zoo", "2026-01-02"), item("Car")],
			"vault",
		),
	).toEqual({
		hasHeadings: true,
		usedVaults: 1,
		groups: [
			["a", ["Zoo", "Car"]],
			["b", ["Bank"]],
		],
	});
});

test("a tag has the same colour wherever its name stands", () => {
	expect(tagColor(" reisen")).toBe(tagColor("Reisen"));
	expect(tagColor("Arbeit")).not.toBe(tagColor("Reisen"));
});

test("an Item whose Vault is gone is still there", () => {
	const { groups } = arranged(
		[item("Open", "gone"), item("Bank", "b")],
		"vault",
	);
	expect(groups).toEqual([
		["b", ["Bank"]],
		["gone", ["Open"]],
	]);
});

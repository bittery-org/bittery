import { expect, test } from "bun:test";
import { arrange, type Sorting } from "./arrange";
import type { Item } from "./items-provider";
import { rankTags, TagColors } from "./tags";

const item = (title: string, vaultId = "a", updatedAt = "2026-01-01") =>
	({ title, vaultId, updatedAt }) as Item;
const arranged = (items: Item[], sorting: Sorting) => {
	const { groups, hasHeadings } = arrange(items, {
		sorting,
		vaultIds: ["b", "a"],
		changedAt: ({ updatedAt }) => updatedAt,
		timeWord: (moment) => moment.slice(0, 7),
	});
	return {
		hasHeadings,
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

test("what was changed last stands on top, under its time", () => {
	const dates = ["2026-01-03", "2026-02-01", "2026-01-09", "2025-01-01"];
	const items = [...dates, "2026-02-04"].map((date) => item(date, "a", date));
	expect(arranged(items, "changed").groups).toEqual([
		["2026-02", ["2026-02-04", "2026-02-01"]],
		["2026-01", ["2026-01-09", "2026-01-03"]],
		["2025-01", ["2025-01-01"]],
	]);
});

test("a tag keeps its colour when others overtake it", () => {
	const uses = (...tags: string[]) => tags.map((tag) => ({ tags: [tag] }));
	const colors = new TagColors();
	colors.add(rankTags(uses("Reisen", "Reisen", "Arbeit")));
	colors.add(rankTags(uses("Reisen", "Arbeit", "Arbeit", "Schule")));
	expect(["Reisen", "Arbeit", "Schule"].map((tag) => colors.of(tag))).toEqual([
		0, 1, 2,
	]);
});

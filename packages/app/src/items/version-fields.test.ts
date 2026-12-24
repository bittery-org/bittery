import { expect, test } from "bun:test";
import type { Item } from "./items-provider";
import { differingFields, distanceWord } from "./version-fields";

const item = (
	theirs: Partial<Item>,
	own: Partial<Item>,
	differs: readonly string[],
) =>
	({
		category: "login",
		title: "Netflix",
		tags: [],
		...theirs,
		ownVersion: { title: "Netflix", tags: [], hasTotp: false, ...own, differs },
	}) as unknown as Item;

test("only what differs is shown, in the order of an open Item", () => {
	const fields = differingFields(
		item(
			{ username: "lena", password: "von Jonas", notes: "neu" },
			{ username: "lena", password: "von Lena" },
			["notes", "password"],
		),
	);
	expect(fields.map(({ name, isSecret }) => [name, isSecret])).toEqual([
		["password", true],
		["notes", true],
	]);
	expect(fields[0]).toMatchObject({ own: "von Lena", theirs: "von Jonas" });
	expect(fields[1]?.theirs).toBe("neu");
	expect(fields[1]?.own).not.toBe("");
});

test("two different keys of one-time codes are told apart, without a word of them", () => {
	const [field] = differingFields(
		item({ hasTotp: true }, { hasTotp: true } as Partial<Item>, ["totpSecret"]),
	);
	expect(field?.own).not.toBe(field?.theirs);
	expect(field?.isSecret).toBe(false);
});

test("a field that nobody here knows does not get lost", () => {
	expect(differingFields(item({}, {}, ["somethingNew"]))).toHaveLength(1);
});

test("the distance says who was first", () => {
	const at = (updatedAt: string) =>
		distanceWord({
			updatedAt,
			ownVersion: { changedAt: "2026-12-24T12:00:00Z" },
		} as unknown as Item);
	const words = [
		at("2026-12-24T11:58:00Z"),
		at("2026-12-24T12:02:00Z"),
		at("2026-12-24T11:59:50Z"),
		at("2026-12-21T12:00:00Z"),
	];
	expect(new Set(words).size).toBe(4);
	expect(words[0]).toContain("2");
	expect(words[3]).toContain("3");
});

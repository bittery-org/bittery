import { expect, test } from "bun:test";
import type { ImportItemDraft } from "@bittery/client-runtime/client";
import { findShortForm, withoutShortForm } from "./short-forms";

const items = (...titles: string[]) =>
	titles.map(
		(title) =>
			({
				draft: { category: "login", data: { title, username: "lena" } },
				favorite: true,
			}) as ImportItemDraft,
	);
const titlesOf = (list: readonly ImportItemDraft[]) =>
	list.map(({ draft }) => draft.data.title);

const lindenhof = items(
	"AB · Lindenhof - Basic Auth",
	"AB · Lindenhof - Webmail",
	"AB · Shop",
	"AB·Router",
	"AB · Hosting",
	"Kaffeemaschine",
);

test("what most titles begin with is the short form, and only that goes", () => {
	const found = findShortForm(lindenhof);
	expect(found).toMatchObject({ separator: "·", shortForm: "AB" });
	if (!found) throw new Error("There is one.");
	expect(titlesOf(withoutShortForm(lindenhof, found))).toEqual([
		"Lindenhof - Basic Auth",
		"Lindenhof - Webmail",
		"Shop",
		"Router",
		"Hosting",
		"Kaffeemaschine",
	]);
	expect(withoutShortForm(lindenhof, found)[0]).toMatchObject({
		draft: { category: "login", data: { username: "lena" } },
		favorite: true,
	});
});

test("every separator counts, and a short form is written in capitals", () => {
	for (const separator of ["·", "-", "|", ":", "_"]) {
		const titles = ["a", "b", "c", "d", "e"].map(
			(it) => `ws1${separator}${it}`,
		);
		expect(findShortForm(items(...titles))).toMatchObject({
			beginning: "ws1",
			separator,
			shortForm: "WS1",
			titles: ["a", "b", "c", "d", "e"],
		});
	}
});

test("a title that would be empty stays as it is", () => {
	const list = items("AB - 1", "AB - 2", "AB - 3", "AB - 4", "AB -", "AB - ");
	const found = findShortForm(list);
	if (!found) throw new Error("There is one.");
	expect(titlesOf(withoutShortForm(list, found)).slice(-2)).toEqual([
		"AB -",
		"AB - ",
	]);
});

test("without at least five, without most of them, or without a separator there is none", () => {
	const four = ["AB - 1", "AB - 2", "AB - 3", "AB - 4"];
	expect(findShortForm(items(...four))).toBeNull();
	expect(findShortForm(items(...four, "AB - 5"))).not.toBeNull();
	expect(
		findShortForm(items(...four, "AB - 5", "a", "b", "c", "d", "e")),
	).toBeNull();
	expect(
		findShortForm(items("AB 1", "AB 2", "AB 3", "AB 4", "AB 5")),
	).toBeNull();
	expect(
		findShortForm(
			items(...[1, 2, 3, 4, 5].map((it) => `http://${it}.example`)),
		),
	).toBeNull();
	expect(
		findShortForm(items(...[1, 2, 3, 4, 5].map((it) => `Kunden - ${it}`))),
	).toBeNull();
});

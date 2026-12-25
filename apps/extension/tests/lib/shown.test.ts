import { beforeEach, expect, test } from "bun:test";
import { openPage } from "../page";

const { describeShown, findShown, hasUnclearField } = await import(
	"../../src/lib/field-detection/shown"
);

/** Nothing in it says what a field is for. The names change with every visit. */
const form = (visit: string, more = "") => `<form>
	<label>Teilnehmer <input name="a${visit}" id="a${visit}"></label>
	<label>Merkwort <input name="b${visit}" id="b${visit}"></label>${more}
	<button>Los</button></form>`;
const field = (id: string) => document.getElementById(id) as HTMLInputElement;
const show = () => {
	const shown = describeShown({ userName: field("a1"), password: field("b1") });
	if (!shown) throw new Error("There is no form.");
	return shown;
};
const found = (...shown: ReturnType<typeof show>[]) =>
	findShown(shown).map(({ input, value }) => [value, input.id]);

beforeEach(() => openPage(form("1")));

test("the fields are found again, also under other names", () => {
	const shown = show();
	openPage(form("2"));
	expect(found(shown)).toEqual([
		["userName", "a2"],
		["password", "b2"],
	]);
});

test("nothing that somebody typed is part of it", () => {
	field("a1").value = "mira";
	field("b1").value = "secret";
	const kept = JSON.stringify(show());
	expect(kept).not.toContain("mira");
	expect(kept).not.toContain("secret");
});

test("a form that looks different, or stands there twice, gets nothing", () => {
	const shown = show();
	openPage(form("1", '<label>Filiale <input name="c"></label>'));
	expect(found(shown)).toEqual([]);
	openPage(form("1") + form("2"));
	expect(found(shown)).toEqual([]);
});

test("a field that nobody can see any more gets nothing", () => {
	const shown = show();
	field("b1").style.display = "none";
	expect(found(shown)).toEqual([["userName", "a1"]]);
});

test("only a form that Bittery cannot read has something to show", () => {
	expect(hasUnclearField()).toBe(true);
	for (const page of [
		'<form role="search"><input type="search" name="q"></form>',
		'<form><label>Suche <input name="q"></label></form>',
		'<form><h1>Newsletter</h1><input type="email" name="mail"></form>',
		`<form><h1>Konto anlegen</h1><label>Spitzname <input name="x"></label>
			<label>E-Mail <input type="email"></label>
			<label>Neues Passwort <input type="password"></label></form>`,
	]) {
		openPage(page);
		expect({ page, has: hasUnclearField() }).toEqual({ page, has: false });
	}
});

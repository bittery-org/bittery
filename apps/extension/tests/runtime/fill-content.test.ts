import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import type { FilledValue } from "@bittery/client-runtime/client";
import { alphaOf } from "../../src/lib/field-detection/recognize";
import { openPage, styles } from "../page";

const {
	fieldAt,
	fillFields,
	newPasswordFields,
	nextStep,
	offeredValues,
	pageFields,
	rememberFields,
} = await import("../../src/runtime/fill-content");

const form = (name: string) =>
	readFileSync(`${import.meta.dir}/../lib/forms/${name}.html`, "utf8");
const values: FilledValue[] = [
	{ value: "userName", text: "mira" },
	{ value: "password", text: "old password" },
	{ value: "oneTimeCode", text: "123456" },
];

function fill(name: string, texts = values): Record<string, string> {
	openPage(form(name));
	fillFields(pageFields(document), texts);
	const inputs = [...document.querySelectorAll("input")];
	return Object.fromEntries(
		inputs.filter(({ value }) => value).map(({ id, value }) => [id, value]),
	);
}

test("a page asks only for what it has fields for", () => {
	const wanted = (name: string) => {
		openPage(form(name));
		return [...new Set(pageFields(document).map(({ value }) => value))].sort();
	};
	expect(wanted("steps-1-user-name")).toEqual(["userName"]);
	expect(wanted("steps-2-password")).toContain("password");
	expect(wanted("steps-3-code")).toEqual(["oneTimeCode"]);
	expect(wanted("card-german")).toEqual([
		"cardCvv",
		"cardExpiry",
		"cardName",
		"cardNumber",
	]);
	expect(wanted("checkout-as-guest")).toEqual([
		"city",
		"email",
		"name",
		"postalCode",
		"street",
	]);
	// Nobody sends an address to a newsletter, and whoever signs up has no login yet.
	expect(wanted("newsletter-with-name")).toEqual([]);
	expect(wanted("sign-up-german")).not.toContain("userName");
});

test("a field that nobody comes across counts for no person", () => {
	const field = (value: string, left: number) =>
		`<input autocomplete="${value}" style="position:absolute;left:${left}px">`;
	openPage(
		`<form>${field("name", 0)}${field("tel", 4000)}${field("email", 300)}</form>`,
	);
	expect(offeredValues("person")).toEqual(["name", "email"]);
	expect(offeredValues("card")).toEqual([]);
});

test("what is cut away counts for nobody, and what somebody can scroll to does", () => {
	const field = (around: string, left = 0) =>
		`<div style="${around}"><input autocomplete="name" style="left:${left}px"></div>`;
	const isSeen = (html: string) => {
		openPage(`<form>${html}<input autocomplete="email"></form>`);
		return offeredValues("person").includes("name");
	};
	for (const hidden of [
		field("height:0px;overflow-y:hidden"),
		field("height:0px;overflow-x:clip;overflow-y:clip"),
		field("height:0px;overflow-y:auto"),
		field("overflow-x:hidden", 900),
		`<div style="height:0px;overflow-y:hidden">${field("")}</div>`,
	])
		expect({ hidden, isSeen: isSeen(hidden) }).toEqual({
			hidden,
			isSeen: false,
		});
	for (const seen of [
		field("height:0px"),
		field("overflow-x:auto", 900),
		field("height:50px;overflow-y:hidden"),
		// It stands somewhere else than in the box around it.
		'<div style="height:0px;overflow-y:hidden"><input autocomplete="name" style="position:fixed"></div>',
	])
		expect({ seen, isSeen: isSeen(seen) }).toEqual({ seen, isSeen: true });
});

test("the date of a card goes into one field or two, and into lists", () => {
	const date: FilledValue[] = [{ value: "cardExpiry", text: "08/29" }];
	expect(fill("card-german", date)).toEqual({ k3: "08/29" });
	expect(fill("card-and-address", date)).toEqual({
		expmonth: "08",
		expyear: "2029",
	});
	openPage(`<form><input autocomplete="cc-number">
		<select autocomplete="cc-exp-month"><option value="">MM<option value="7">07<option value="8">08</select>
		<select autocomplete="cc-exp-year"><option value="">YY<option>28<option>29</select></form>`);
	fillFields(pageFields(document), date);
	const lists = [...document.querySelectorAll("select")];
	expect(lists.map(({ value }) => value)).toEqual(["8", "29"]);
});

test("the old password goes only where the page asks for it", () => {
	const filled = fill("change-password");
	expect(filled.old).toBe("old password");
	expect(filled.new).toBeUndefined();
	expect(filled.again).toBeUndefined();
});

test("a trap that nobody can see stays empty", () => {
	const filled = Object.values(fill("trap-beside-login"));
	expect(filled.toSorted()).toEqual(["mira", "old password"]);
});

test("a code goes into its single fields, and the focus to the last one", () => {
	fill("code-in-six-fields");
	const digits = [1, 2, 3, 4, 5, 6].map(
		(place) => (document.getElementById(`d${place}`) as HTMLInputElement).value,
	);
	expect(digits.join("")).toBe("123456");
	expect(document.activeElement?.id).toBe("d6");
});

test("how much a colour covers does not depend on how it is written", () => {
	for (const [color, alpha] of [
		["rgb(255, 255, 255)", 1],
		["rgba(0, 0, 0, 0)", 0],
		["rgba(255, 255, 255, 0.8)", 0.8],
		["oklch(0.94 0.01 285)", 1],
		["oklch(0.94 0.01 285 / 0)", 0],
		["color(srgb 1 1 1 / 0.25)", 0.25],
		["rgb(255 255 255 / 50%)", 0.5],
		["transparent", 0],
	] as const)
		expect({ color, alpha: alphaOf(color) }).toEqual({ color, alpha });
});

test("the next page wants only what is empty, and says whose sign-in it is", () => {
	const wanted = (name: string) => {
		openPage(form(name));
		const { fields, userName } = nextStep(document);
		return { values: fields.map(({ value }) => value), userName };
	};
	expect(wanted("steps-1-user-name").values).toEqual([]);
	expect(wanted("steps-2-password").values).toEqual(["password"]);
	expect(wanted("steps-3-code").values).toEqual(["oneTimeCode"]);
	// Neither a card nor an address comes by itself.
	expect(wanted("card-german").values).toEqual([]);

	openPage(form("steps-2-password"));
	const [field] = nextStep(document).fields;
	if (field) field.input.value = "typed by hand";
	expect(nextStep(document).fields).toEqual([]);
});

test("a new password goes into its field and the one to repeat it, and never into another", () => {
	openPage(form("change-password"));
	const text = "made just now";
	fillFields(newPasswordFields(document), [{ value: "newPassword", text }]);
	const typed = (id: string) =>
		(document.getElementById(id) as HTMLInputElement).value;
	expect([typed("old"), typed("new"), typed("again")]).toEqual([
		"",
		text,
		text,
	]);
	openPage(form("steps-2-password"));
	expect(newPasswordFields(document)).toEqual([]);
});

test("a click looks at its own form, and at each style once", () => {
	const fields = (form: number) =>
		Array.from({ length: 10 }, (_, at) => `<input name="f${form}-${at}">`).join(
			"",
		);
	const forms = [1, 2, 3, 4].map(
		(form) => `<form><div><div>${fields(form)}</div></div></form>`,
	);
	openPage(
		`${forms.join("")}<form id="own"><input id="name" autocomplete="username"><input type="password"></form>`,
	);
	styles.asked = 0;
	const at = document.getElementById("name") as HTMLInputElement;
	expect(fieldAt(at)?.values).toEqual(["userName", "password"]);
	expect(styles.asked).toBeLessThan(15);
	styles.asked = 0;
	pageFields(document);
	// Not for all that is around it once more at every field.
	expect(styles.asked).toBeLessThan(120);
});

test("the form of the field that somebody chose at gets it, whatever stands before it", () => {
	const login = (name: string) =>
		`<form><h2>Sign in</h2><input id="${name}-name" autocomplete="username"><input id="${name}-word" type="password" autocomplete="current-password"></form>`;
	openPage(login("staff") + login("client"));
	const at = (id: string) => document.getElementById(id) as HTMLInputElement;
	const ids = (from: HTMLInputElement) =>
		pageFields(document, from).map(({ input }) => input.id);
	expect(ids(at("client-name"))).toEqual(["client-name", "client-word"]);
	expect(ids(at("staff-word"))).toEqual(["staff-name", "staff-word"]);
});

test("whoever goes from a field into the list was in this field last", () => {
	const login = (name: string) =>
		`<form><h2>Sign in</h2><input id="${name}" autocomplete="username"><input type="password" autocomplete="current-password"></form>`;
	openPage(
		`${login("staff")}${login("client")}<div id="list" tabindex="0"></div>`,
	);
	rememberFields();
	for (const id of ["client", "list"])
		document
			.getElementById(id)
			?.dispatchEvent(new Event("focusin", { bubbles: true }));
	expect(pageFields(document)[0]?.input.id).toBe("client");
});

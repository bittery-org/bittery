import { expect, test } from "bun:test";
import { readFileSync } from "node:fs";
import { openPage } from "../page";

const { fillFields, loginFields } = await import(
	"../../src/runtime/fill-content"
);

const form = (name: string) =>
	readFileSync(`${import.meta.dir}/../lib/forms/${name}.html`, "utf8");
const values = {
	userName: "mira",
	password: "old password",
	oneTimeCode: "123456",
};

function fill(name: string): Record<string, string> {
	openPage(form(name));
	fillFields(loginFields(document), values);
	const inputs = [...document.querySelectorAll("input")];
	return Object.fromEntries(
		inputs.filter(({ value }) => value).map(({ id, value }) => [id, value]),
	);
}

test("a page asks only for what it has fields for", () => {
	const wanted = (name: string) => {
		openPage(form(name));
		return Object.keys(loginFields(document)).sort();
	};
	expect(wanted("steps-1-user-name")).toEqual(["userName"]);
	expect(wanted("steps-2-password")).toContain("password");
	expect(wanted("steps-3-code")).toEqual(["oneTimeCode"]);
	for (const name of ["sign-up-german", "newsletter-with-name", "contact"])
		expect({ name, wanted: wanted(name) }).toEqual({ name, wanted: [] });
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

import { expect, test } from "bun:test";
import { isEmail } from "./email";

test("what still has a bracket of a mail program is no address", () => {
	expect(isEmail("ada@example.org")).toBe(true);
	for (const text of [
		"<ada@example.org",
		"ada@example.org>",
		"a<b@example.org",
	])
		expect(isEmail(text)).toBe(false);
});

import { expect, test } from "bun:test";
// First, as on a page that needs a date before it needs a word.
import { formatDate } from "./format-browser";
import { overwriteGetLocale } from "./paraglide/runtime";

test("a date follows the language that is chosen after its module has loaded", () => {
	overwriteGetLocale(() => "de");
	expect(
		formatDate("2026-12-28T12:00:00Z", { day: "numeric", month: "long" }),
	).toBe("28. Dezember");
});

import { afterEach, expect, test } from "bun:test";
import { overwriteGetLocale } from "@bittery/i18n/paraglide/runtime";
import { asBirthday, storedBirthday, writtenBirthday } from "./birthday";

const speak = (locale: "de" | "en") => overwriteGetLocale(() => locale);
afterEach(() => speak("en"));

/** One key after the other, as somebody types it. */
const typed = (keys: string) =>
	[...keys].reduce((text, key) => asBirthday(text + key, text), "");

test("a birthday is written as the language of the app has it", () => {
	speak("de");
	expect(writtenBirthday("1984-05-14")).toBe("14.05.1984");
	expect(typed("14051984")).toBe("14.05.1984");
	expect(typed("1.5.1984")).toBe("01.05.1984");
	expect(storedBirthday("14.05.1984")).toBe("1984-05-14");
	speak("en");
	expect(writtenBirthday("1984-05-14")).toBe("05/14/1984");
	expect(storedBirthday("05/14/1984")).toBe("1984-05-14");
});

test("a sign can be deleted, and a day that does not exist is none", () => {
	speak("de");
	expect(asBirthday("14.05", "14.05.")).toBe("14.05");
	expect(storedBirthday("31.02.1984")).toBeNull();
	expect(storedBirthday("14.05.")).toBeNull();
	expect(writtenBirthday("May 1984")).toBe("May 1984");
});

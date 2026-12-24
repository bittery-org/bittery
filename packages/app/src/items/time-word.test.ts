import { expect, test } from "bun:test";
import "@bittery/i18n/react/browser";

// Half past midnight in Berlin, but still the evening before in UTC, where the Server is.
process.env.TZ = "Europe/Berlin";
const { longDate, timeWord } = await import("./time-word");
const AFTER_MIDNIGHT = "2026-10-12T22:30:00Z";

test("a date is the one on the calendar of the person who reads it", () => {
	expect(longDate(AFTER_MIDNIGHT)).toBe("October 13, 2026");
	expect(longDate("2026-10-12T21:30:00Z")).toBe("October 12, 2026");
});

test("today and yesterday end at the midnight of that person", () => {
	const now = new Date("2026-10-13T08:00:00Z");
	expect(timeWord(AFTER_MIDNIGHT, now)).toBe("Today");
	expect(timeWord("2026-10-12T21:30:00Z", now)).toBe("Yesterday");
	expect(timeWord("2026-10-07T12:00:00Z", now)).toBe("In the last 7 days");
	expect(timeWord("2026-10-02T12:00:00Z", now)).toBe("Earlier in October");
	expect(timeWord("2026-08-02T12:00:00Z", now)).toBe("August");
	expect(timeWord("2025-12-02T12:00:00Z", now)).toBe("December 2025");
});

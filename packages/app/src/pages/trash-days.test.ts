import { expect, test } from "bun:test";
import { daysInTrash, daysLeft } from "./trash-days";

const now = new Date("2026-12-23T10:00:00Z").getTime();

test("an Item can be brought back for 90 days", () => {
	expect(daysLeft("2026-12-23T09:00:00Z", now)).toBe(90);
	expect(daysLeft("2026-12-20T10:00:00Z", now)).toBe(87);
	// The last day is still a day, and nobody reads "0 days left" while it is there.
	expect(daysLeft("2026-09-24T12:00:00Z", now)).toBe(1);
	expect(daysLeft("2026-09-01T10:00:00Z", now)).toBe(0);
	expect(daysInTrash("2026-12-20T09:00:00Z", now)).toBe(3);
	expect(daysInTrash("2026-12-23T11:00:00Z", now)).toBe(0);
});

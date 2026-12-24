import { expect, test } from "bun:test";
import { m } from "@bittery/i18n/paraglide/messages";
import { validityOf } from "./share-moment";

const now = new Date(2026, 11, 24, 18, 0);
const left = (end: Date) =>
	validityOf({ status: "active", expiresAt: end.toISOString() }, now.getTime());

test("how long a link is open follows the calendar, not the hours", () => {
	expect(left(new Date(2026, 11, 24, 21, 0))).toBe(
		m.share_left_hours({ count: 3 }),
	);
	expect(left(new Date(2026, 11, 25, 1, 0))).toBe(m.share_left_tomorrow());
	expect(left(new Date(2026, 11, 25, 23, 0))).toBe(m.share_left_tomorrow());
	expect(left(new Date(2026, 11, 26, 1, 0))).toBe(
		m.share_left_days({ count: 2 }),
	);
	expect(left(new Date(2026, 11, 24, 17, 0))).toBe(m.share_link_expired());
});

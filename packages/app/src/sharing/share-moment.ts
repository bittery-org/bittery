import type { ShareLinkSummary } from "@bittery/client-runtime/protocol";
import { formatDate } from "@bittery/i18n/format/browser";
import { m } from "@bittery/i18n/paraglide/messages";

const HOUR_MS = 3_600_000;
const DAY_MS = 24 * HOUR_MS;

/** How long a link can be valid. The Server knows two weeks as well, but nobody needs five to choose from. */
export const DURATIONS = {
	"1hour": { ms: HOUR_MS, label: () => m.share_for_hour() },
	"1day": { ms: DAY_MS, label: () => m.share_for_day() },
	"7days": { ms: 7 * DAY_MS, label: () => m.share_for_week() },
	"30days": { ms: 30 * DAY_MS, label: () => m.share_for_month() },
} as const;
export type Duration = keyof typeof DURATIONS;

/** "on Thursday, 31 December at 10:24", on the clock of the person who reads it. */
export function momentOf(date: Date, now = new Date()): string {
	const time = formatDate(date, { hour: "2-digit", minute: "2-digit" });
	return date.toDateString() === now.toDateString()
		? m.moment_today({ time })
		: m.moment_on({
				date: formatDate(date, {
					weekday: "long",
					day: "numeric",
					month: "long",
				}),
				time,
			});
}

/** How long a link still opens something, or why it does not any more. */
export function validityOf(
	link: Pick<ShareLinkSummary, "status" | "expiresAt">,
	now = Date.now(),
): string {
	switch (link.status) {
		case "expired":
			return m.share_link_expired();
		case "exhausted":
			return m.share_link_used();
		case "revoked":
			return m.share_link_revoked();
		case "active": {
			const end = new Date(link.expiresAt);
			const left = end.getTime() - now;
			if (left <= 0) return m.share_link_expired();
			const midnight = (date: Date) => new Date(date).setHours(0, 0, 0, 0);
			// Rounded, because a day with the change of the clocks has another length.
			const days = Math.round(
				(midnight(end) - midnight(new Date(now))) / DAY_MS,
			);
			if (days > 1) return m.share_left_days({ count: days });
			if (days === 1) return m.share_left_tomorrow();
			const hours = Math.round(left / HOUR_MS);
			if (hours < 1) return m.share_left_minutes();
			return hours === 1
				? m.share_left_hour()
				: m.share_left_hours({ count: hours });
		}
	}
}

export function openedWord(times: number): string {
	if (times === 0) return m.share_opened_never();
	if (times === 1) return m.share_opened_once();
	return times === 2
		? m.share_opened_twice()
		: m.share_opened_times({ count: times });
}

type ForSomebody = Pick<ShareLinkSummary, "allowedEmail">;

export const whoMay = ({ allowedEmail }: ForSomebody): string =>
	allowedEmail === null
		? m.share_anyone()
		: m.share_only({ people: allowedEmail });

/** The same in as few words as a list of several has room for. */
export const whoItIsFor = ({ allowedEmail }: ForSomebody): string =>
	allowedEmail ?? m.share_anyone();

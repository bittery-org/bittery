import { formatDate } from "@bittery/i18n/format/browser";
import { m } from "@bittery/i18n/paraglide/messages";

const DAY_MS = 86_400_000;
const startOfDay = (date: Date) =>
	new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();

/** "12 October 2026", on the calendar of the person who reads it. */
export const longDate = (moment: string) =>
	formatDate(new Date(moment), { dateStyle: "long" });

/** "Today", "In the last 7 days", "October": what stands above Items that were changed at one time. */
export function timeWord(changedAt: string, now = new Date()): string {
	const date = new Date(changedAt);
	const days = Math.round((startOfDay(now) - startOfDay(date)) / DAY_MS);
	if (days < 1) return m.time_today();
	if (days < 2) return m.time_yesterday();
	if (days < 8) return m.time_last_week();
	const isThisYear = date.getFullYear() === now.getFullYear();
	const month = formatDate(date, {
		month: "long",
		...(!isThisYear && { year: "numeric" }),
	});
	return isThisYear && date.getMonth() === now.getMonth()
		? m.time_earlier_in({ month })
		: month;
}

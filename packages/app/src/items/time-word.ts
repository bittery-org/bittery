import { formatDate } from "@bittery/i18n/format/browser";
import { m } from "@bittery/i18n/paraglide/messages";

const DAY_MS = 86_400_000;
const startOfDay = (date: Date) =>
	new Date(date.getFullYear(), date.getMonth(), date.getDate()).getTime();

/** "12 October 2026", on the calendar of the person who reads it. */
export const longDate = (moment: string) =>
	formatDate(new Date(moment), { dateStyle: "long" });

/**
 * "Today", "In the last 7 days", "October": what stands above Items that were changed at one time. For a
 * list it is asked once, so that each month is put into words only once.
 */
export function timeWords(now = new Date()): (changedAt: string) => string {
	const today = startOfDay(now);
	const months = new Map<string, string>();
	const monthWord = (date: Date) => {
		const isThisYear = date.getFullYear() === now.getFullYear();
		const month = formatDate(date, {
			month: "long",
			...(!isThisYear && { year: "numeric" }),
		});
		return isThisYear && date.getMonth() === now.getMonth()
			? m.time_earlier_in({ month })
			: month;
	};
	return (changedAt) => {
		const date = new Date(changedAt);
		const days = Math.round((today - startOfDay(date)) / DAY_MS);
		if (days < 1) return m.time_today();
		if (days < 2) return m.time_yesterday();
		if (days < 8) return m.time_last_week();
		const month = `${date.getFullYear()} ${date.getMonth()}`;
		const word = months.get(month) ?? monthWord(date);
		months.set(month, word);
		return word;
	};
}

export const timeWord = (changedAt: string, now?: Date): string =>
	timeWords(now)(changedAt);

import { formatDate } from "@bittery/i18n/format/browser";
import { getLocale } from "@bittery/i18n/paraglide/runtime";

export const isToday = (moment: string, now = new Date()): boolean =>
	new Date(moment).toDateString() === now.toDateString();

/** "March 2025". Nobody needs to know the day. */
export const monthOf = (moment: string): string =>
	formatDate(new Date(moment), { month: "long", year: "numeric" });

const STEPS = [
	["day", 86_400],
	["hour", 3_600],
	["minute", 60],
] as const;

/** "12 minutes ago", or `null` for less than a minute. */
export function ago(moment: string, now = Date.now()): string | null {
	const seconds = (now - Date.parse(moment)) / 1000;
	const step = STEPS.find(([, length]) => seconds >= length);
	if (!step) return null;
	return new Intl.RelativeTimeFormat(getLocale()).format(
		-Math.floor(seconds / step[1]),
		step[0],
	);
}

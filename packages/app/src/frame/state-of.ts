import { formatDate } from "@bittery/i18n/format/browser";

type Sentence = (parts: { time: string }) => string;
type SentenceWithDay = (parts: { day: string; time: string }) => string;

/** How old something is: "10:12", and with its day if that was not today. */
export function sayStateOf(
	completeAt: string,
	today: Sentence,
	earlier: SentenceWithDay,
	now = new Date(),
): string {
	const date = new Date(completeAt);
	const time = formatDate(date, { timeStyle: "short" });
	return date.toDateString() === now.toDateString()
		? today({ time })
		: earlier({ day: formatDate(date, { dateStyle: "long" }), time });
}

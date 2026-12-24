import { getLocale } from "@bittery/i18n/paraglide/runtime";
import { longDate } from "./time-word";

/** In which order somebody writes a date in the language of the app, and what stands between its parts. */
const writing = () =>
	getLocale() === "de"
		? { sign: ".", order: ["day", "month", "year"] as const }
		: { sign: "/", order: ["month", "day", "year"] as const };

const STORED = /^(\d{4})-(\d{2})-(\d{2})$/;

/** "14.05.1984" for what is stored as "1984-05-14". Whatever an import brought along stays as it is. */
export function writtenBirthday(stored: string): string {
	const [, year, month, day] = STORED.exec(stored.trim()) ?? [];
	if (!year || !month || !day) return stored;
	const { sign, order } = writing();
	return order.map((part) => ({ day, month, year })[part]).join(sign);
}

/** How it is stored, or nothing if there is no such day. */
export function storedBirthday(written: string): string | null {
	const { order } = writing();
	const numbers = /^(\d{2})\D(\d{2})\D(\d{4})$/.exec(written.trim());
	if (!numbers) return null;
	const part = (name: "day" | "month" | "year") =>
		numbers[order.indexOf(name) + 1] ?? "";
	const stored = `${part("year")}-${part("month")}-${part("day")}`;
	const date = new Date(`${stored}T12:00:00Z`);
	return !Number.isNaN(date.getTime()) && date.toISOString().startsWith(stored)
		? stored
		: null;
}

/** Puts the signs in while somebody types. Whoever writes "1." means the first. */
export function asBirthday(text: string, before: string): string {
	if (STORED.test(text.trim())) return writtenBirthday(text);
	const { sign } = writing();
	const isDeleting = text.length < before.length;
	const digits = text
		.replace(/(?<!\d)\d(?=\D)/g, (digit) => `0${digit}`)
		.replace(/\D/g, "")
		.slice(0, 8);
	const parts = [digits.slice(0, 2), digits.slice(2, 4), digits.slice(4)];
	const isAtSign = digits.length === 2 || digits.length === 4;
	return (
		parts.filter(Boolean).join(sign) + (isAtSign && !isDeleting ? sign : "")
	);
}

/** As a sentence says it: "14 May 1984". */
export const birthdayWord = (stored: string): string =>
	STORED.test(stored) ? longDate(`${stored}T12:00:00`) : stored;

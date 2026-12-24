/**
 * Fills in what a person chose in the small window. It asks for what the page has fields for, and gets
 * the values only for the page that it runs in.
 */

import type { FilledValue, PageValue } from "@bittery/client-runtime/client";
import { parseExpiryDate } from "@bittery/shared/credit-card";
import type { FieldValue } from "../lib/field-detection/purpose";
import {
	type RecognizedField,
	recognizeFields,
} from "../lib/field-detection/recognize";
import {
	FILL_IN,
	type FillKind,
	type FromFillPage,
	LOOK_FOR_FIELDS,
	type ToFillPage,
} from "./fill-messages";
import { connectToRuntime, FILL_PORT } from "./wake";

type Control = RecognizedField["input"];

/** A field for a new password never gets the old one, so it is not here. */
const FROM_ITEM: Partial<Record<FieldValue, [FillKind, PageValue]>> = {
	username: ["login", "userName"],
	currentPassword: ["login", "password"],
	code: ["login", "oneTimeCode"],
	cardNumber: ["card", "cardNumber"],
	cardName: ["card", "cardName"],
	cardExpiry: ["card", "cardExpiry"],
	cardExpiryMonth: ["card", "cardExpiry"],
	cardExpiryYear: ["card", "cardExpiry"],
	cardCvv: ["card", "cardCvv"],
	name: ["person", "name"],
	firstName: ["person", "firstName"],
	lastName: ["person", "lastName"],
	email: ["person", "email"],
	phone: ["person", "phone"],
	street: ["person", "street"],
	city: ["person", "city"],
	state: ["person", "state"],
	postalCode: ["person", "postalCode"],
	country: ["person", "country"],
	dateOfBirth: ["person", "dateOfBirth"],
};

interface Field {
	input: Control;
	meaning: FieldValue;
	kind: FillKind;
	value: PageValue;
}

/** The fields that something goes into. Of several forms for signing in only one counts. */
export function pageFields(root: Document): Field[] {
	const fields = recognizeFields(root).flatMap(
		({ input, meaning }): Field[] => {
			const from = FROM_ITEM[meaning.value];
			if (from === undefined) return [];
			const [kind, value] = from;
			if (meaning.purpose === "newsletter") return [];
			// Whoever signs up has no login yet.
			if (kind === "login" && meaning.purpose === "signUp") return [];
			return [{ input, meaning: meaning.value, kind, value }];
		},
	);
	const first = (value: PageValue) => fields.find((it) => it.value === value);
	const form = (first("password") ?? first("userName"))?.input.form;
	return fields.filter(
		({ kind, value, input }) =>
			kind !== "login" ||
			// It may stand in a form of its own, beside the one for the login.
			value === "oneTimeCode" ||
			input.form === form,
	);
}

/** What goes into this field. A page may want a part of it, or want it in its own way. */
function textFor({ meaning, input }: Field, text: string): string | undefined {
	if (meaning !== "cardExpiryMonth" && meaning !== "cardExpiryYear")
		return text;
	const date = parseExpiryDate(text);
	if (date === null) return undefined;
	if (meaning === "cardExpiryMonth") return String(date.month).padStart(2, "0");
	const isShort = input instanceof HTMLInputElement && input.maxLength === 2;
	return String(date.year).slice(isShort ? -2 : 0);
}

/** The value of the entry in a list that says the same, or nothing. */
function choiceFor(list: HTMLSelectElement, text: string): string | undefined {
	const plain = (words: string) =>
		words
			.trim()
			.toLowerCase()
			.replace(/^0+(?=\d)/, "");
	const wanted = [
		plain(text),
		...(/^20\d\d$/.test(text) ? [text.slice(2)] : []),
	];
	return [...list.options].find(
		(it) => wanted.includes(plain(it.value)) || wanted.includes(plain(it.text)),
	)?.value;
}

export function fillFields(
	fields: readonly Field[],
	values: readonly FilledValue[],
): void {
	let last: Control | undefined;
	for (const { value, text } of values) {
		const wanting = fields.filter((field) => field.value === value);
		// A code may have a field for each digit.
		const isSplit =
			value === "oneTimeCode" &&
			(wanting[0]?.input as HTMLInputElement | undefined)?.maxLength === 1;
		for (const [at, field] of wanting.entries()) {
			const { input } = field;
			const wanted = isSplit ? (text[at] ?? "") : textFor(field, text);
			const next =
				wanted !== undefined && input instanceof HTMLSelectElement
					? choiceFor(input, wanted)
					: wanted;
			if (next === undefined) continue;
			input.value = next;
			input.dispatchEvent(new Event("input", { bubbles: true }));
			input.dispatchEvent(new Event("change", { bubbles: true }));
			last = input;
		}
	}
	// Enter then sends the form.
	last?.focus();
}

export async function fillPage(): Promise<void> {
	const port = await connectToRuntime(FILL_PORT);
	const fields = pageFields(document);
	port.onMessage.addListener((values: ToFillPage) => {
		fillFields(fields, values);
		port.postMessage({ type: "done" } satisfies FromFillPage);
	});
	const values = [...new Set(fields.map(({ value }) => value))];
	port.postMessage({ type: "wanted", values } satisfies FromFillPage);
}

export function answerTheWindow(): void {
	chrome.runtime.onMessage.addListener((message, _sender, answer) => {
		if (message === LOOK_FOR_FIELDS)
			answer([...new Set(pageFields(document).map(({ kind }) => kind))]);
		if (message === FILL_IN) void fillPage().catch(() => {});
	});
}

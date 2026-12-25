/**
 * Fills in what a person chose in the small window. It asks for what the page has fields for, and gets
 * the values only for the page that it runs in.
 */

import type { PageValue } from "@bittery/client-runtime/client";
import { parseExpiryDate } from "@bittery/shared/credit-card";
import type { FieldValue } from "../lib/field-detection/purpose";
import {
	type RecognizedField,
	recognizeFields,
} from "../lib/field-detection/recognize";
import { hasUnclearField } from "../lib/field-detection/shown";
import {
	FILL_IN,
	FILL_NEW,
	type FillKind,
	type FromFillPage,
	LOOK_FOR_FIELDS,
	NEXT_STEP,
	type PageFields,
	type ToFillPage,
	type WantedValue,
} from "./fill-messages";
import type { Shortcut } from "./shortcut-messages";
import { learnShown, shownFields, wasShown } from "./shown-content";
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

const MEANS = {
	userName: "username",
	password: "currentPassword",
	oneTimeCode: "code",
	newPassword: "newPassword",
} satisfies Record<Exclude<Shortcut, "login">, FieldValue>;

export interface Field {
	input: Control;
	part: Element;
	meaning: FieldValue;
	kind: FillKind;
	value: WantedValue;
}

/** The field that somebody was in last. */
let visited: EventTarget | null = null;

export function rememberFields(): void {
	const remember = ({ target }: Event) => {
		visited = target;
	};
	document.addEventListener("focusin", remember, true);
}

/**
 * The fields that something goes into. Of each kind only those that stand together with the one
 * somebody was in, or with the first one: whatever a page has elsewhere, nobody thinks of there.
 */
export function pageFields(root: Document): Field[] {
	const fields = recognizeFields(root).flatMap(
		({ input, part, meaning }): Field[] => {
			const from = FROM_ITEM[meaning.value];
			if (from === undefined || meaning.purpose === "newsletter") return [];
			const [kind, value] = from;
			// Whoever signs up has no login yet.
			if (kind === "login" && meaning.purpose === "signUp") return [];
			return [{ input, part, meaning: meaning.value, kind, value }];
		},
	);
	// What a page says itself counts first.
	if (!fields.some(({ kind }) => kind === "login"))
		for (const { input, part, value } of shownFields()) {
			const meaning = value === "password" ? "currentPassword" : "username";
			fields.push({ input, part, meaning, kind: "login", value });
		}
	const partFor = (kind: FillKind) => {
		const all = fields.filter((it) => it.kind === kind);
		const first = (value: PageValue) => all.find((it) => it.value === value);
		const was = all.find(({ input }) => input === visited);
		return (was ?? first("password") ?? first("userName") ?? all[0])?.part;
	};
	const parts = {
		login: partFor("login"),
		card: partFor("card"),
		person: partFor("person"),
	};
	return fields.filter(
		({ kind, value, part }) =>
			// It may stand in a form of its own, beside the one for the login.
			value === "oneTimeCode" || part === parts[kind],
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
	values: Readonly<ToFillPage>,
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

async function askFor(
	fields: readonly Field[],
	question: (values: WantedValue[]) => FromFillPage,
): Promise<void> {
	const port = await connectToRuntime(FILL_PORT);
	port.onMessage.addListener((values: ToFillPage) => {
		fillFields(fields, values);
		port.postMessage({ type: "done" } satisfies FromFillPage);
	});
	port.postMessage(question([...new Set(fields.map(({ value }) => value))]));
}

/** Before somebody looks for a login in the page, so that what was shown here before counts. */
async function learnFields(): Promise<void> {
	const isClear = pageFields(document).some(({ kind }) => kind === "login");
	if (!isClear && hasUnclearField()) await learnShown();
}

/** For a new password, with the one to repeat it, where somebody was last or in the first form. */
export function newPasswordFields(root: Document): Field[] {
	const fields = recognizeFields(root).flatMap(
		({ input, part, meaning }): Field[] =>
			meaning.value === "newPassword"
				? [
						{
							input,
							part,
							meaning: meaning.value,
							kind: "login",
							value: "newPassword",
						},
					]
				: [],
	);
	const was = fields.find(({ input }) => input === visited) ?? fields[0];
	return fields.filter(({ part }) => part === was?.part);
}

/** Into the field that somebody named, with the one to repeat it when Bittery knows both. */
export function fillNewPassword(input?: Control): Promise<void> {
	const known = newPasswordFields(document);
	if (input && !known.some((it) => it.input === input))
		return fillField(input, "newPassword");
	return askFor(known, (values) => ({ type: "wanted", values }));
}

async function lookForFields(): Promise<PageFields> {
	await learnFields().catch(() => {});
	const kinds = [...new Set(pageFields(document).map(({ kind }) => kind))];
	const isUnclear = !kinds.includes("login") && hasUnclearField();
	return {
		kinds,
		takesNew: newPasswordFields(document).length > 0,
		unclear: isUnclear ? (wasShown() ? "changed" : "new") : null,
	};
}

export async function fillPage(): Promise<void> {
	await learnFields();
	return askFor(pageFields(document), (values) => ({ type: "wanted", values }));
}

/** Into exactly this field, also where Bittery does not know what it is for. */
export function fillField(
	input: Control,
	value: Exclude<Shortcut, "login">,
): Promise<void> {
	const field = { input, part: input, kind: "login", value } as const;
	return askFor([{ ...field, meaning: MEANS[value] }], (values) => ({
		type: "wanted",
		values,
	}));
}

export async function hasLoginFields(): Promise<boolean> {
	await learnFields().catch(() => {});
	return pageFields(document).some(({ kind }) => kind === "login");
}

/** What the page wants after the first step, and whose sign-in it says that this is. */
export function nextStep(root: Document): {
	fields: Field[];
	userName: string | null;
} {
	const fields = pageFields(root).filter(({ kind }) => kind === "login");
	const name =
		fields.find(({ value }) => value === "userName")?.input ??
		// On its own page for the password a website repeats the name where only we see it.
		fields[0]?.part.querySelector<HTMLInputElement>(
			"input[autocomplete~=username i]",
		);
	return {
		// Whoever has begun to type wants to go on.
		fields: fields.filter(
			({ value, input }) => value !== "userName" && input.value === "",
		),
		userName: name?.value || null,
	};
}

/** Only once at a time, because the document asks again and again. */
let isAsking = false;

async function fillNext(): Promise<void> {
	await learnFields();
	const { fields, userName } = nextStep(document);
	if (isAsking || fields.length === 0) return;
	isAsking = true;
	try {
		await askFor(fields, (values) => ({
			type: "next",
			values: values.filter((it) => it !== "newPassword"),
			userName,
		}));
	} finally {
		isAsking = false;
	}
}

export function answerTheWindow(): void {
	chrome.runtime.onMessage.addListener((message, _sender, answer) => {
		if (message === LOOK_FOR_FIELDS) {
			void lookForFields().then(answer);
			return true;
		}
		if (message === FILL_IN) void fillPage().catch(() => {});
		if (message === FILL_NEW) void fillNewPassword().catch(() => {});
		if (message === NEXT_STEP) {
			answer(true);
			void fillNext().catch(() => {});
		}
	});
}

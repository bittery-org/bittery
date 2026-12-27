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
	KIND_OF,
	LOOK_FOR_FIELDS,
	NEXT_STEP,
	type PageFields,
	type ToFillPage,
	type WantedValue,
} from "./fill-messages";
import type { Shortcut } from "./shortcut-messages";
import { learnShown, shownFields, wasShown } from "./shown-content";
import { connectToRuntime, FILL_PORT } from "./wake";
import { noteFilled } from "./written";

type Control = RecognizedField["input"];

/** A field for a new password never gets the old one, so it is not here. */
const FROM_ITEM: Partial<Record<FieldValue, PageValue>> = {
	username: "userName",
	currentPassword: "password",
	code: "oneTimeCode",
	cardNumber: "cardNumber",
	cardName: "cardName",
	cardExpiry: "cardExpiry",
	cardExpiryMonth: "cardExpiry",
	cardExpiryYear: "cardExpiry",
	cardCvv: "cardCvv",
	name: "name",
	firstName: "firstName",
	lastName: "lastName",
	email: "email",
	phone: "phone",
	street: "street",
	city: "city",
	state: "state",
	postalCode: "postalCode",
	country: "country",
	dateOfBirth: "dateOfBirth",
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
let visited: Control | null = null;

export function rememberFields(): void {
	const remember = ({ target }: Event) => {
		// The list stands in the page as well, and nothing goes into it.
		if (
			target instanceof HTMLInputElement ||
			target instanceof HTMLSelectElement
		)
			visited = target;
	};
	document.addEventListener("focusin", remember, true);
}

/** Those that an Item has something for. */
const itemFields = (found: readonly RecognizedField[]): Field[] =>
	found.flatMap(({ input, part, meaning }) => {
		const value = FROM_ITEM[meaning.value];
		if (value === undefined || meaning.purpose === "newsletter") return [];
		const kind = KIND_OF[value];
		// Whoever gives away more than a login sees where it goes.
		if (kind !== "login" && !isNear(input)) return [];
		// Whoever signs up has no login yet.
		if (kind === "login" && meaning.purpose === "signUp") return [];
		return [{ input, part, meaning: meaning.value, kind, value }];
	});

const newFields = (found: readonly RecognizedField[]): Field[] =>
	found.flatMap(({ input, part, meaning }) =>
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

const valuesOf = (fields: readonly Field[], kind: FillKind): PageValue[] => [
	...new Set(
		fields.flatMap((it) =>
			it.kind === kind && it.value !== "newPassword" ? [it.value] : [],
		),
	),
];

/** What this field is for, and what its form wants besides. It looks at nothing else. */
export function fieldAt(
	input: Control,
): { field: Field; values: PageValue[] } | undefined {
	const found = recognizeFields(document, input);
	let fields = itemFields(found);
	const isIt = (it: Field) => it.input === input;
	let field = [...fields, ...newFields(found)].find(isIt);
	if (!field && wasShown()) {
		fields = pageFields(document, input);
		field = fields.find(isIt);
	}
	return field && { field, values: valuesOf(fields, field.kind) };
}

/**
 * The fields that something goes into. Of each kind only those that stand together with `from`, the one
 * somebody is in or was in last, or with the first one: whatever a page has elsewhere, nobody thinks of
 * there.
 */
export function pageFields(
	root: Document,
	from: Control | null = visited,
): Field[] {
	const fields = itemFields(recognizeFields(root));
	// What a page says itself counts first.
	if (!fields.some(({ kind }) => kind === "login"))
		for (const { input, part, value } of shownFields()) {
			const meaning = value === "password" ? "currentPassword" : "username";
			fields.push({ input, part, meaning, kind: "login", value });
		}
	const partFor = (kind: FillKind) => {
		const all = fields.filter((it) => it.kind === kind);
		const first = (value: PageValue) => all.find((it) => it.value === value);
		const was = all.find(({ input }) => input === from);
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

/** Further away than this many screens nobody looks. */
const FAR_SCREENS = 3;

/** Whether somebody sees it now, or only has to scroll down or up a little. */
function isNear(input: Control): boolean {
	const { left, right, top, bottom } = input.getBoundingClientRect();
	const { innerWidth, innerHeight } = window;
	const far = FAR_SCREENS * innerHeight;
	return (
		right > 0 && left < innerWidth && bottom > -far && top < innerHeight + far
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
): boolean {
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
			noteFilled(input, next);
			input.value = next;
			input.dispatchEvent(new Event("input", { bubbles: true }));
			input.dispatchEvent(new Event("change", { bubbles: true }));
			last = input;
		}
	}
	// Enter then sends the form.
	last?.focus();
	return last !== undefined;
}

/** Whether something came into the page. */
async function askFor(
	fields: readonly Field[],
	question: (values: WantedValue[]) => FromFillPage,
): Promise<boolean> {
	const address = location.href;
	const port = await connectToRuntime(FILL_PORT);
	return new Promise((resolve) => {
		port.onDisconnect.addListener(() => resolve(false));
		port.onMessage.addListener((values: ToFillPage) => {
			const isFilled =
				address === location.href &&
				fields.every(({ input }) => input.isConnected) &&
				fillFields(fields, values);
			if (isFilled) port.postMessage({ type: "done" } satisfies FromFillPage);
			else port.disconnect();
			resolve(isFilled);
		});
		port.postMessage(question([...new Set(fields.map(({ value }) => value))]));
	});
}

/** Before somebody looks for a login in the page, so that what was shown here before counts. */
async function learnFields(): Promise<void> {
	const isClear = pageFields(document).some(({ kind }) => kind === "login");
	if (!isClear && hasUnclearField()) await learnShown();
}

/** For a new password, with the one to repeat it, where somebody was last or in the first form. */
export function newPasswordFields(
	root: Document,
	from: Control | null = visited,
): Field[] {
	const fields = newFields(recognizeFields(root));
	const was = fields.find(({ input }) => input === from) ?? fields[0];
	return fields.filter(({ part }) => part === was?.part);
}

/** Into the field that somebody named, with the one to repeat it when Bittery knows both. */
export function fillNewPassword(input?: Control): Promise<boolean> {
	const known = newPasswordFields(document, input);
	if (input && !known.some((it) => it.input === input))
		return fillField(input, "newPassword");
	return askFor(known, (values) => ({ type: "wanted", values }));
}

/** What the page has fields for, together with this one. */
export const offeredValues = (kind: FillKind, from?: Control): PageValue[] =>
	valuesOf(pageFields(document, from), kind);

async function lookForFields(): Promise<PageFields> {
	await learnFields().catch(() => {});
	const fields = pageFields(document);
	const kinds = [...new Set(fields.map(({ kind }) => kind))];
	const values = {
		login: valuesOf(fields, "login"),
		card: valuesOf(fields, "card"),
		person: valuesOf(fields, "person"),
	};
	const isUnclear = !kinds.includes("login") && hasUnclearField();
	return {
		kinds,
		values,
		takesNew: newPasswordFields(document).length > 0,
		unclear: isUnclear ? (wasShown() ? "changed" : "new") : null,
	};
}

/** With the field that the choice was made at, wherever the focus went for that. */
export async function fillPage(from?: Control): Promise<boolean> {
	await learnFields();
	return askFor(pageFields(document, from), (values) => ({
		type: "wanted",
		values,
	}));
}

/** Into exactly this field, also where Bittery does not know what it is for. */
export function fillField(
	input: Control,
	value: Exclude<Shortcut, "login">,
): Promise<boolean> {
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

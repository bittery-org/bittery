/**
 * Fills in what a person chose in the small window. It asks for what the page has fields for, and gets
 * the values only for the page that it runs in.
 */

import type { LoginValue, LoginValues } from "@bittery/client-runtime/client";
import {
	type RecognizedField,
	recognizeFields,
} from "../lib/field-detection/recognize";
import {
	FILL_IN,
	type FromFillPage,
	LOOK_FOR_FIELDS,
	type ToFillPage,
} from "./fill-messages";
import { connectToRuntime, FILL_PORT } from "./wake";

type Fields = Partial<Record<LoginValue, HTMLInputElement[]>>;

/** The fields of the one form for signing in. A field for a new password never gets the old one. */
export function loginFields(root: Document): Fields {
	const all = recognizeFields(root).filter(
		(field): field is RecognizedField & { input: HTMLInputElement } =>
			field.input instanceof HTMLInputElement &&
			field.meaning.purpose !== "signUp",
	);
	const formOf = (value: string) =>
		all.find(({ meaning }) => meaning.value === value)?.input.form;
	const has = (value: string) =>
		all.some(({ meaning }) => meaning.value === value);
	const form = has("currentPassword")
		? formOf("currentPassword")
		: formOf("username");
	const inputs = (value: string, isAnywhere = false) =>
		all
			.filter(
				({ meaning, input }) =>
					meaning.value === value && (isAnywhere || input.form === form),
			)
			.map(({ input }) => input);
	const fields: Fields = {
		userName: inputs("username"),
		password: inputs("currentPassword"),
		// It may stand in a form of its own, beside the one for the login.
		oneTimeCode: inputs("code", true),
	};
	return Object.fromEntries(
		Object.entries(fields).filter(([, found]) => found.length > 0),
	);
}

export function fillFields(fields: Fields, values: LoginValues): void {
	let last: HTMLInputElement | undefined;
	const write = (input: HTMLInputElement, value: string) => {
		input.value = value;
		input.dispatchEvent(new Event("input", { bubbles: true }));
		input.dispatchEvent(new Event("change", { bubbles: true }));
		last = input;
	};
	for (const name of ["userName", "password", "oneTimeCode"] as const) {
		const value = values[name];
		const inputs = fields[name] ?? [];
		if (!value) continue;
		// A code may have a field for each digit.
		const isSplit = name === "oneTimeCode" && inputs[0]?.maxLength === 1;
		for (const [at, input] of inputs.entries())
			write(input, isSplit ? (value[at] ?? "") : value);
	}
	// Enter then sends the form.
	last?.focus();
}

async function fill(): Promise<void> {
	const port = await connectToRuntime(FILL_PORT);
	const fields = loginFields(document);
	port.onMessage.addListener((values: ToFillPage) => {
		fillFields(fields, values);
		port.postMessage({ type: "done" } satisfies FromFillPage);
	});
	const values = Object.keys(fields) as LoginValue[];
	port.postMessage({ type: "wanted", values } satisfies FromFillPage);
}

export function answerTheWindow(): void {
	chrome.runtime.onMessage.addListener((message, _sender, answer) => {
		if (message === LOOK_FOR_FIELDS)
			answer(Object.keys(loginFields(document)).length > 0);
		if (message === FILL_IN) void fill().catch(() => {});
	});
}

import type { FieldMeaning } from "../lib/field-detection/purpose";
import {
	isFieldVisible,
	recognizeFields,
} from "../lib/field-detection/recognize";
import { contentState } from "./state";

/**
 * Remembers what the fields are for. A field that means nothing right now keeps what it meant:
 * pages switch their fields off while they send a form, and that is when a login gets saved.
 */
export function recognize(root: Document | ShadowRoot): void {
	for (const { input, meaning } of recognizeFields(root)) {
		// Lists to choose from are recognized, but nothing fills them in yet.
		if (input instanceof HTMLInputElement) {
			contentState.recognized.set(input, meaning);
		}
	}
}

/** Whether this field takes the user name of a login that exists. */
export function isLoginName({ purpose, value }: FieldMeaning): boolean {
	return value === "username" && purpose !== "signUp";
}

/** The fields of a form that take this value of an Item and that somebody can see. */
export function fieldsToFill(
	form: HTMLFormElement | null,
	value: "username" | "currentPassword" | "code",
): HTMLInputElement[] {
	return Array.from(contentState.recognized)
		.filter(
			([input, meaning]) =>
				input.form === form &&
				meaning.value === value &&
				(value !== "username" || isLoginName(meaning)) &&
				!input.disabled &&
				!input.readOnly &&
				isFieldVisible(input),
		)
		.map(([input]) => input);
}

export function fillInput(input: HTMLInputElement, value: string): void {
	input.value = value;
	input.dispatchEvent(new Event("input", { bubbles: true }));
	input.dispatchEvent(new Event("change", { bubbles: true }));
}

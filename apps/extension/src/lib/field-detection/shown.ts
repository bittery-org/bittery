/** Fields that a page does not explain. Somebody shows them once, and Bittery finds them again. */

import { mayBeLogin } from "./purpose";
import {
	type Control,
	describe,
	isFieldVisible,
	labelOf,
	NOT_FILLED_IN,
	PART_OF_A_PAGE,
	recognizeFields,
} from "./recognize";

/** What somebody can show. */
export type ShownValue = "userName" | "password";

/** One form on one page. Only places, never what was in them. */
export interface ShownForm {
	/** What the form looked like. When it looks different, the places mean nothing any more. */
	form: string;
	/** Which field it is, counted from the top. */
	userName: number | null;
	password: number | null;
}

export interface ShownField {
	input: HTMLInputElement;
	part: Element;
	value: ShownValue;
}

export const LONGEST_FORM = 4_000;

/** Also those inside the building blocks of a page, where `querySelectorAll` does not look. */
function controlsIn(root: ParentNode): Control[] {
	return [...root.querySelectorAll("*")].flatMap((element) => {
		if (element.shadowRoot) return controlsIn(element.shadowRoot);
		const isControl =
			(element instanceof HTMLInputElement ||
				element instanceof HTMLSelectElement) &&
			!NOT_FILLED_IN.has(element.type);
		return isControl ? [element] : [];
	});
}

/** The form around it, or what stands in for one, also around its building block. */
function partOf(input: Control): Element {
	if (input.form) return input.form;
	for (let at: Element = input; ; ) {
		const part = at.closest(PART_OF_A_PAGE);
		if (part) return part;
		const root = at.getRootNode();
		if (!(root instanceof ShadowRoot)) return document.documentElement;
		at = root.host;
	}
}

function forms(): Map<Element, Control[]> {
	const found = new Map<Element, Control[]>();
	for (const input of controlsIn(document)) {
		const part = partOf(input);
		found.set(part, [...(found.get(part) ?? []), input]);
	}
	return found;
}

/** Names often change with every visit. What a person reads at a field does not. */
const looksOf = (inputs: readonly Control[]) =>
	JSON.stringify(
		inputs.map((input) => {
			const placeholder =
				input instanceof HTMLInputElement ? input.placeholder : "";
			const words = `${labelOf(input)} ${placeholder}`.trim();
			return [input.type, words || input.name];
		}),
	).slice(0, LONGEST_FORM);

export const isTypedIn = (target: unknown): target is HTMLInputElement =>
	target instanceof HTMLInputElement &&
	["text", "password", "email", "tel", "number"].includes(target.type) &&
	!target.disabled &&
	isFieldVisible(target);

/** Whether the page has a field that could be for a login, in a form that Bittery cannot read. */
export function hasUnclearField(): boolean {
	const clear = new Set(recognizeFields(document).map(({ part }) => part));
	return [...forms()].some(
		([part, inputs]) => !clear.has(part) && inputs.some(isUnclear),
	);
}

export const isUnclear = (input: unknown): boolean =>
	isTypedIn(input) && mayBeLogin(describe(input));

/** Everything else that somebody can type into, in the same form. */
export const othersInForm = (input: HTMLInputElement): HTMLInputElement[] =>
	(forms().get(partOf(input)) ?? [])
		.filter(isTypedIn)
		.filter((other) => other !== input);

export function describeShown(
	fields: Partial<Record<ShownValue, HTMLInputElement>>,
): ShownForm | null {
	const any = fields.userName ?? fields.password;
	const inputs = any && forms().get(partOf(any));
	if (!inputs) return null;
	const placeOf = (input: HTMLInputElement | undefined) => {
		const place = input ? inputs.indexOf(input) : -1;
		return place < 0 ? null : place;
	};
	return {
		form: looksOf(inputs),
		userName: placeOf(fields.userName),
		password: placeOf(fields.password),
	};
}

/** The fields that somebody showed, if exactly one form still looks like it did then. */
export function findShown(shown: readonly ShownForm[]): ShownField[] {
	if (shown.length === 0) return [];
	const fitting = [...forms()].flatMap(([part, inputs]) => {
		const looks = looksOf(inputs);
		const known = shown.find(({ form }) => form === looks);
		return known ? [{ part, inputs, known }] : [];
	});
	const [only] = fitting;
	if (!only || fitting.length > 1) return [];
	return (["userName", "password"] as const).flatMap((value) => {
		const input = only.inputs[only.known[value] ?? -1];
		return isTypedIn(input) ? [{ input, part: only.part, value }] : [];
	});
}

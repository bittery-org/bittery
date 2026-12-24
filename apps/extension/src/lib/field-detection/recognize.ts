import {
	type FieldDescription,
	type FieldMeaning,
	fieldPurposes,
} from "./purpose";

type Control = HTMLInputElement | HTMLSelectElement;

export interface RecognizedField {
	input: Control;
	/** The form, or what stands in for one. */
	part: Element;
	meaning: FieldMeaning;
}

const NOT_FILLED_IN = new Set([
	"button",
	"checkbox",
	"color",
	"file",
	"hidden",
	"image",
	"radio",
	"range",
	"reset",
	"submit",
]);

/** Fields without a form belong together if they stand in the same part of the page. */
const PART_OF_A_PAGE =
	"form, dialog, [role=dialog], [role=search], header, nav, main, aside, section, article, footer";

const HEADING = "h1, h2, h3, h4, [role=heading]";

const pageAutocomplete = new WeakMap<Control, string>();

/** Keeps the browser's own list away and remembers what the page had written there. */
export function replaceAutocomplete(input: Control, value: string): void {
	if (!pageAutocomplete.has(input)) {
		pageAutocomplete.set(input, input.getAttribute("autocomplete") ?? "");
	}
	input.setAttribute("autocomplete", value);
}

const textOf = (element: Element | null | undefined) =>
	element?.textContent?.trim() ?? "";

function labelOf(input: Control): string {
	const root = input.getRootNode() as Document | ShadowRoot;
	const labelledBy = (input.getAttribute("aria-labelledby") ?? "")
		.split(/\s+/)
		.filter(Boolean)
		.map((id) => textOf(root.getElementById(id)));
	const labels = Array.from(input.labels ?? [], (label) => {
		// A label around a list would bring all its options along.
		const copy = label.cloneNode(true) as HTMLElement;
		for (const control of copy.querySelectorAll("select, button")) {
			control.remove();
		}
		return textOf(copy);
	});
	return [...labels, ...labelledBy, input.getAttribute("aria-label")].join(" ");
}

/** Less than this nobody sees, also when several elements around it do it together. */
const FAINTEST = 0.1;

/**
 * A page can hide a field in many ways, to catch robots with it or to get more than somebody thinks
 * they give.
 */
export function isFieldVisible(input: Control): boolean {
	if (!input.isConnected) return false;
	const isRendered = input.checkVisibility?.({
		contentVisibilityAuto: true,
		opacityProperty: true,
		visibilityProperty: true,
	});
	if (isRendered === false) return false;
	const box = input.getBoundingClientRect();
	if (box.width < 2 || box.height < 2) return false;
	if (box.right + window.scrollX <= 0 || box.bottom + window.scrollY <= 0) {
		return false;
	}
	let strength = 1;
	for (
		let element: Element | null = input;
		element;
		element = element.parentElement
	) {
		const style = getComputedStyle(element);
		strength *= strengthOf(style);
		if (style.display === "none" || strength < FAINTEST) return false;
		if (element === input && style.visibility === "hidden") return false;
		if (element !== input && style.overflow === "hidden") {
			const around = element.getBoundingClientRect();
			if (around.width < 2 || around.height < 2) return false;
		}
	}
	return !isCovered(input, box);
}

function strengthOf({ opacity, filter }: CSSStyleDeclaration): number {
	const [, amount = "1", percent] =
		/opacity\(([\d.]+)(%?)\)/.exec(filter ?? "") ?? [];
	return Number(opacity || 1) * (Number(amount) / (percent ? 100 : 1));
}

/** Whether something else stands on all of it, or it is cut away. Only the browser knows the order. */
function isCovered(input: Control, box: DOMRect): boolean {
	const root = input.getRootNode() as Document | ShadowRoot;
	if (!root.elementsFromPoint) return false;
	const places = [0.1, 0.3, 0.5, 0.7, 0.9]
		.map((part) => [box.left + box.width * part, box.top + box.height / 2])
		.filter(
			([x = 0, y = 0]) =>
				x >= 0 && y >= 0 && x < window.innerWidth && y < window.innerHeight,
		);
	// Nobody can say it for a field that somebody still has to scroll to.
	if (places.length === 0) return false;
	return places.every(([x = 0, y = 0]) => {
		const stack = root.elementsFromPoint(x, y);
		const at = stack.indexOf(input);
		return at === -1 || stack.slice(0, at).some(isOpaque);
	});
}

function isOpaque(element: Element): boolean {
	if (element.matches("img, video, canvas, iframe, object")) return true;
	const { backgroundColor, backgroundImage } = getComputedStyle(element);
	const [, alpha = "1"] =
		/^rgba\(.*[,/]\s*([\d.]+)\)$/.exec(backgroundColor) ?? [];
	return backgroundImage !== "none" || Number(alpha) > 0.5;
}

function describe(input: Control): FieldDescription {
	const isInput = input instanceof HTMLInputElement;
	return {
		type: input.type,
		autocomplete:
			pageAutocomplete.get(input) ?? input.getAttribute("autocomplete") ?? "",
		words: [
			labelOf(input),
			input.name,
			input.id,
			isInput ? input.placeholder : "",
		].join(" "),
		maxLength: isInput ? input.maxLength : -1,
		isVisible:
			!input.disabled &&
			!(isInput && input.readOnly) &&
			!input.closest("[aria-hidden=true]") &&
			isFieldVisible(input),
	};
}

/** The heading of a form often stands before it and not in it. */
function headingBefore(part: Element): string {
	for (
		let around: Element | null = part;
		around && around !== document.body;
		around = around.parentElement
	) {
		for (
			let before = around.previousElementSibling;
			before;
			before = before.previousElementSibling
		) {
			if (before.matches(HEADING)) return textOf(before);
			// Whatever stands before another form belongs to that one.
			if (before.querySelector("input")) return "";
		}
	}
	return "";
}

function wordsOf(part: Element): string {
	const attributes = ["id", "name", "class", "action", "aria-label", "role"];
	const texts = part.querySelectorAll(
		`${HEADING}, legend, button, [role=button]`,
	);
	const buttons = part.querySelectorAll<HTMLInputElement>(
		"input[type=submit], input[type=button]",
	);
	return [
		...attributes.map((name) => part.getAttribute(name) ?? ""),
		headingBefore(part),
		...Array.from(texts, textOf),
		...Array.from(buttons, ({ value }) => value),
	].join(" ");
}

function sendingButton(part: Element): string {
	const button = part.querySelector<HTMLButtonElement | HTMLInputElement>(
		"button:not([type]), button[type=submit], input[type=submit]",
	);
	return textOf(button) || (button?.value ?? "");
}

/** Says for the fields of a page what they are for. Fields that mean nothing are left out. */
export function recognizeFields(
	root: Document | ShadowRoot,
): RecognizedField[] {
	const parts = new Map<Element, Control[]>();
	for (const input of root.querySelectorAll<Control>("input, select")) {
		if (NOT_FILLED_IN.has(input.type)) continue;
		const part =
			input.form ??
			input.closest(PART_OF_A_PAGE) ??
			root.firstElementChild ??
			input;
		parts.set(part, [...(parts.get(part) ?? []), input]);
	}
	return Array.from(parts).flatMap(([part, inputs]) => {
		const meanings = part.matches("[role=search]")
			? []
			: fieldPurposes({
					words: wordsOf(part),
					send: sendingButton(part),
					fields: inputs.map(describe),
				});
		return inputs.flatMap((input, index) => {
			const meaning = meanings[index];
			return meaning ? [{ input, part, meaning }] : [];
		});
	});
}

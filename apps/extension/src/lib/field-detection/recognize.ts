import {
	type FieldDescription,
	type FieldMeaning,
	fieldPurposes,
} from "./purpose";

export type Control = HTMLInputElement | HTMLSelectElement;

export interface RecognizedField {
	input: Control;
	/** The form, or what stands in for one. */
	part: Element;
	meaning: FieldMeaning;
}

export const NOT_FILLED_IN = new Set([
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
export const PART_OF_A_PAGE =
	"form, dialog, [role=dialog], [role=search], header, nav, main, aside, section, article, footer";

const HEADING = "h1, h2, h3, h4, [role=heading]";

const textOf = (element: Element | null | undefined) =>
	element?.textContent?.trim() ?? "";

export function labelOf(input: Control): string {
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
	for (let element: Element | null = input; element; element = above(element)) {
		const style = getComputedStyle(element);
		strength *= strengthOf(style);
		if (style.display === "none" || strength < FAINTEST) return false;
		if (element === input && style.visibility === "hidden") return false;
	}
	return !isCutAway(input, box) && !isCovered(input, box);
}

/** What stands around it, also from inside a building block of the page. */
const above = (element: Element): Element | null => {
	const root = element.getRootNode();
	return (
		element.assignedSlot ??
		element.parentElement ??
		(root instanceof ShadowRoot ? root.host : null)
	);
};

const CUTS = /hidden|clip/;
const SCROLLS = /auto|scroll/;

/** Whether what stands around it leaves nothing of it that somebody sees or can scroll to. */
function isCutAway(input: Control, box: DOMRect): boolean {
	const page = [document.body, document.documentElement];
	let across = [box.left, box.right] as const;
	let down = [box.top, box.bottom] as const;
	/** What is left of a line between two others, or all of what somebody can scroll to. */
	const rest = (
		overflow: string,
		[from, to]: readonly [number, number],
		...[begin, end]: readonly [number, number]
	): readonly [number, number] =>
		CUTS.test(overflow)
			? [Math.max(from, begin), Math.min(to, end)]
			: SCROLLS.test(overflow)
				? [begin, end]
				: [from, to];
	const isGone = () => across[1] - across[0] < 2 || down[1] - down[0] < 2;
	let { position } = getComputedStyle(input);
	for (
		let around = above(input);
		around && !page.includes(around as HTMLElement);
		around = above(around)
	) {
		const style = getComputedStyle(around);
		const isPlace = (style.transform || "none") !== "none";
		// It only cuts what is placed inside it.
		if (position === "fixed" && !isPlace) continue;
		if (position === "absolute" && !isPlace && style.position === "static")
			continue;
		position = style.position;
		const { left, right, top, bottom } = around.getBoundingClientRect();
		across = rest(style.overflowX, across, left, right);
		down = rest(style.overflowY, down, top, bottom);
		if (isGone()) return true;
	}
	// Nobody can scroll the page to the side then.
	if (page.some((it) => CUTS.test(getComputedStyle(it).overflowX)))
		across = rest("hidden", across, 0, window.innerWidth);
	return isGone();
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
	return backgroundImage !== "none" || alphaOf(backgroundColor) > 0.5;
}

/** How much a colour covers. The browser writes it behind a slash, and only in `rgba()` as the fourth. */
export function alphaOf(color: string): number {
	const [, amount, percent] =
		/(?:\/|^rgba\((?:[^,]+,){3})\s*([\d.e-]+)(%?)\s*\)$/.exec(color) ?? [];
	if (amount === undefined) return color === "transparent" ? 0 : 1;
	return Number(amount) / (percent ? 100 : 1);
}

export function describe(input: Control): FieldDescription {
	const isInput = input instanceof HTMLInputElement;
	return {
		type: input.type,
		autocomplete: input.getAttribute("autocomplete") ?? "",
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

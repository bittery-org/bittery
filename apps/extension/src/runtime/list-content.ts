/**
 * Shows the list at the field that somebody is in. What is in it stands in a frame of the Extension,
 * so neither the page nor this script can read it or choose for the person.
 */

import { NOT_FILLED_IN } from "../lib/field-detection/recognize";
import { isTypedIn, isUnclear } from "../lib/field-detection/shown";
import { type Brightness, brightnessAround } from "../lib/ground";
import { guestLook } from "../look/guest";
import {
	fieldAt,
	fillField,
	fillNewPassword,
	fillPage,
	hasLoginFields,
	offeredValues,
	pageFields,
} from "./fill-content";
import type { FillKind } from "./fill-messages";
import { fitInto, type OpenFrame, openFrame, standOnTop } from "./frame";
import { LIST_AGAIN, type OpenList } from "./list-messages";
import {
	AT_FIELD,
	type AtField,
	type OnlyValue,
	type Shortcut,
} from "./shortcut-messages";
import { knowsShown, learnShown } from "./shown-content";

const SIGN_PX = 26;
const NARROWEST_PX = 304;
const WIDEST_PX = 384;
/** Four rows and a half, so that somebody sees that there are more. */
const HIGHEST_PX = 317;
const GAP_PX = 6;
/** From pressing to letting go. */
const SAME_CLICK_MS = 1_000;

/** The b of the word Bittery. */
const SIGN =
	"M0 16.5C0 7.3 5.8 1.5 15 1.5L22.75 1.5L22.75 38.25C28.2 31.95 35.6 28.5 44.25 28.5C64.4 28.5 79 44.3 79 65.5C79 87.9 62.4 103.5 39.5 103.5C16.6 103.5 0 87.9 0 64.5ZM46.055 71.612A13.725 13.725 0 1 0 34.445 71.612L29.99 85.05L50.51 85.05Z";

const CHECK = "M20 6 9 17l-5-5";

type Control = HTMLInputElement | HTMLSelectElement;

interface Place {
	field: Control;
	kind: FillKind | "newPassword";
	/** Set when somebody wants only this, and in this field. */
	only?: OnlyValue;
	/** The page wants a one-time code here. */
	isCode?: boolean;
	/** Holds the sign, and the list as long as it is open. */
	host: HTMLElement;
	layer: HTMLElement;
	/** Of the website around the field, for the sign and the list alike. */
	brightness: Brightness | null;
	stop: AbortController;
	list?: OpenFrame;
	isOpening?: boolean;
	/** Something was written, so Enter belongs to the page again. */
	hasWritten?: boolean;
	/** What somebody has typed with their own keys, for as long as nothing else stands there. */
	typed?: string;
	/** The key that they have just pressed, until the field has it. */
	key?: string;
	/** Nothing had this in it, so nothing has more than this in it either. */
	missed?: string;
	/** They write while the list is on its way. */
	isBehind?: boolean;
	/** Somebody closed the list. In this field it only comes back when they ask for it. */
	isUnwanted?: boolean;
	height: number;
	/** Where the list stands. */
	at?: string;
}

let place: Place | undefined;

export function offerTheList(): void {
	/** The field that got the focus just now. The click for that says nothing new. */
	let entered: { field: EventTarget; at: number } | undefined;
	const enter = ({ target, isTrusted, type }: Event) => {
		// A page that sets the focus itself has asked for nothing.
		if (!isTrusted || !navigator.userActivation.isActive) return;
		if (place?.field === target) return offer();
		if (place !== undefined && target !== place.host) leave();
		// A page can have hundreds of fields, and most clicks are for none of them.
		if (!(target instanceof HTMLInputElement) || NOT_FILLED_IN.has(target.type))
			return;
		const now = performance.now();
		const isSame =
			entered?.field === target && now - entered.at < SAME_CLICK_MS;
		entered = type === "focusin" ? { field: target, at: now } : undefined;
		if (type === "click" && isSame) return;
		if (stands(target) || knowsShown() || !isUnclear(target)) return;
		// Somebody may have shown it before.
		void learnShown().then(
			() => document.activeElement === target && stands(target),
			() => {},
		);
	};
	/** Whether the sign is in this field now. */
	const stands = (target: EventTarget | null): boolean => {
		if (!(target instanceof HTMLInputElement)) return false;
		const { field, values } = fieldAt(target) ?? {};
		if (!field) return false;
		const isNew = field.value === "newPassword";
		place = stand(target, isNew ? "newPassword" : field.kind);
		// Beside other fields somebody wants the whole login.
		place.isCode = values?.join() === "oneTimeCode";
		offer();
		return true;
	};
	/** Where something stands already, only the sign or the arrow opens the list. */
	const offer = () => {
		if (place?.field.value === "" && !place.isUnwanted) void open();
	};
	document.addEventListener("focusin", enter, true);
	// Somebody can click a field that has the focus already.
	document.addEventListener("click", enter, true);
}

/** Where somebody pressed the right mouse button last. */
let pressed: EventTarget | null = null;

/** For the keys, the right mouse button and the way back from the window. No page can say it. */
export function listenToRuntime(): void {
	document.addEventListener(
		"contextmenu",
		(event) => {
			if (event.isTrusted) pressed = event.composedPath()[0] ?? null;
		},
		true,
	);
	chrome.runtime.onMessage.addListener((message, _sender, answer) => {
		if (message === LIST_AGAIN) return answer(openAgain());
		const { type, shortcut, how } = Object(message) as Partial<AtField>;
		if (type !== AT_FIELD || !shortcut) return;
		void atField(shortcut, how === "fill").then(answer, () => answer(false));
		return true;
	});
}

/** Whether the field is still there. */
function openAgain(): boolean {
	if (!place?.field.isConnected) return false;
	place.field.focus();
	void open();
	return true;
}

/** Whether there is a field for it. */
async function atField(shortcut: Shortcut, fills: boolean): Promise<boolean> {
	if (shortcut === "login") {
		if (!(await hasLoginFields())) return false;
		if (fills) await fillPage();
		else showAt(loginField(), "login");
		return true;
	}
	if (!isTypedIn(pressed)) return false;
	if (shortcut === "newPassword") showAt(pressed, "newPassword");
	else if (fills) await fillField(pressed, shortcut);
	else showAt(pressed, "login", shortcut);
	return true;
}

/** The one that somebody is in, or the first one. */
function loginField(): Control | undefined {
	const fields = pageFields(document)
		.filter(({ kind }) => kind === "login")
		.map(({ input }) => input);
	return fields.find((it) => it === document.activeElement) ?? fields[0];
}

function showAt(
	field: Control | undefined,
	kind: Place["kind"],
	only?: Place["only"],
): void {
	if (!field) return;
	field.focus();
	// The focus may have brought the sign already.
	leave();
	place = { ...stand(field, kind), only };
	void open();
}

/** Puts the sign into the field, in the top layer, where nothing of the page stands above it. */
function stand(field: Control, kind: Place["kind"]): Place {
	const brightness = brightnessAround(field.getBoundingClientRect());
	const { host, layer } = standOnTop();
	const look = guestLook[brightness ?? "light"].sign;
	const sign = document.createElement("button");
	sign.type = "button";
	sign.tabIndex = -1;
	sign.setAttribute("aria-label", "Bittery");
	sign.style.cssText = `position:absolute;width:${SIGN_PX}px;height:${SIGN_PX}px;padding:0;border:0;border-radius:50%;background:${look.background};box-shadow:${look.shadow};color:${look.color};cursor:pointer;display:grid;place-items:center;`;
	sign.append(drawn(false));
	layer.append(sign);

	const stop = new AbortController();
	const { signal } = stop;
	const typed = field.value === "" ? "" : undefined;
	const mine: Place = {
		...{ field, kind, host, layer, brightness, stop, typed },
		height: 0,
	};
	// The field keeps the focus.
	sign.addEventListener("pointerdown", (event) => event.preventDefault());
	sign.addEventListener("click", ({ isTrusted }) => {
		if (!isTrusted) return;
		if (mine.list) mine.list.close();
		else void open();
	});
	const again = () => arrange(mine);
	const options = { signal, passive: true, capture: true };
	window.addEventListener("scroll", again, options);
	window.addEventListener("resize", again, options);
	// Even a distant hint can put a backdrop above the menu in the browser's top layer.
	document.addEventListener(
		"toggle",
		({ isTrusted, target }) => {
			if (
				!isTrusted ||
				!(target instanceof HTMLElement) ||
				!target.matches(":popover-open") ||
				!layer.isConnected
			)
				return;
			const focusedMenu =
				document.activeElement === host ? mine.list?.element : null;
			layer.hidePopover();
			layer.showPopover();
			// Restore a keyboard choice only if focus was lost, never if the page took it.
			if (document.activeElement === document.body)
				focusedMenu?.focus({ preventScroll: true });
			mine.list?.moved();
		},
		options,
	);
	const watcher = new ResizeObserver(again);
	watcher.observe(field);
	watcher.observe(document.documentElement);
	signal.addEventListener("abort", () => watcher.disconnect());
	// Before the page hears them.
	field.addEventListener("keydown", (event) => onKey(mine, event), {
		signal,
		capture: true,
	});
	field.addEventListener(
		"input",
		({ isTrusted }) => {
			if (isTrusted) write(mine);
			// A page empties it when it did not like what was there.
			else if (field.value === "") showFilled(mine, false);
		},
		{ signal },
	);
	field.addEventListener(
		"blur",
		() =>
			// Somebody may be in the list, or in another window. Then the field is still the one they were in.
			setTimeout(() => {
				const { activeElement } = document;
				if (place === mine && activeElement !== host && activeElement !== field)
					leave();
			}),
		{ signal },
	);
	arrange(mine);
	return mine;
}

/** What stands in the sign: the b, or a check while the field has what Bittery put there. */
function drawn(isFilled: boolean): SVGElement {
	const make = (name: string, look: Record<string, string>) => {
		const it = document.createElementNS("http://www.w3.org/2000/svg", name);
		for (const [key, value] of Object.entries(look))
			it.setAttribute(key, value);
		return it as SVGElement;
	};
	const picture = isFilled
		? make("svg", {
				viewBox: "0 0 24 24",
				height: "14",
				fill: "none",
				stroke: "currentColor",
				"stroke-width": "2.5",
				"stroke-linecap": "round",
				"stroke-linejoin": "round",
			})
		: make("svg", {
				viewBox: "0 0 79 105",
				height: "14",
				fill: "currentColor",
			});
	picture.append(make("path", { d: isFilled ? CHECK : SIGN }));
	return picture;
}

const showFilled = ({ layer }: Place, isFilled: boolean) =>
	layer.querySelector("button")?.replaceChildren(drawn(isFilled));

/** In an empty field Enter takes the first row, as long as nobody has written anything. */
const takesEnter = ({ field, list, hasWritten }: Place) =>
	list?.isMarked() && !hasWritten && field.value === "";

/**
 * What stands in the field now, if somebody has typed all of it. A page can write there as well, and see
 * whether the list goes. So only a key counts, and only for the letter that is on it.
 */
function typedNow({ field: { value }, typed, key = "" }: Place) {
	if (value === "") return value;
	const isLetter = key.length === 1 && value.endsWith(key);
	const isShorter = key === "Backspace" || key === "Delete";
	if (typed === undefined || !(isLetter || isShorter)) return undefined;
	const rest = isLetter ? value.slice(0, -1) : value;
	return typed.startsWith(rest) ? value : undefined;
}

/** Whoever types the name or the title of a login finds it in the list. */
function write(mine: Place) {
	const { field, kind, list, missed } = mine;
	mine.hasWritten = true;
	showFilled(mine, false);
	const isName =
		kind === "login" && field.type !== "password" && !takesCode(mine);
	const typed = isName ? typedNow(mine) : undefined;
	const isTakingAway = mine.key === "Backspace" || mine.key === "Delete";
	mine.typed = typed;
	mine.key = undefined;
	if (typed === undefined) {
		mine.isUnwanted = true;
		return list?.close();
	}
	if (mine.isUnwanted) return;
	mine.isBehind = mine.isOpening;
	if (list) list.filter(typed);
	// A page can take letters away as well. Only the key of a person brings the list back.
	else if (isTakingAway && missed !== undefined && !typed.startsWith(missed)) {
		mine.isBehind = true;
		void open();
	}
}

const takesCode = ({ only, isCode }: Place) => isCode || only === "oneTimeCode";

function onKey(mine: Place, event: Event) {
	if (!(event instanceof KeyboardEvent) || !event.isTrusted) return;
	mine.key = event.key;
	if (event.key === "ArrowDown") {
		event.preventDefault();
		// From here on the keys belong to the frame, where no page can press them.
		if (mine.list) mine.list.element.focus();
		else void open();
	} else if (event.key === "Enter" && mine.list && takesEnter(mine)) {
		event.preventDefault();
		event.stopImmediatePropagation();
		// Whoever holds it down began before the list was there.
		if (!event.repeat) mine.list.take();
	} else if (event.key === "Escape" && mine.list) {
		event.preventDefault();
		event.stopPropagation();
		mine.isUnwanted = true;
		mine.list?.close();
	}
}

function arrange(mine: Place) {
	const { field, layer, list, height } = mine;
	if (!field.isConnected) return leave();
	const box = field.getBoundingClientRect();
	layer.style.left = `${box.left}px`;
	layer.style.top = `${box.top}px`;
	const sign = layer.querySelector("button");
	if (sign) {
		sign.style.left = `${box.width - SIGN_PX - 8}px`;
		sign.style.top = `${(box.height - SIGN_PX) / 2}px`;
	}
	if (!list) return;
	const width = Math.min(Math.max(box.width, NARROWEST_PX), WIDEST_PX);
	const below = innerHeight - box.bottom;
	const isBelow = 2 * GAP_PX + height <= below || box.top < below;
	// What does not fit there scrolls in the frame.
	const room = (isBelow ? below : box.top) - 2 * GAP_PX;
	const high = fitInto(room, height, "height");
	const edge = Math.min(0, innerWidth - box.left - width - GAP_PX);
	const left = Math.max(edge, -box.left);
	const top = isBelow ? box.height + GAP_PX : -high - GAP_PX;
	list.element.style.width = `${width}px`;
	list.element.style.height = `${high}px`;
	list.element.style.left = `${left}px`;
	list.element.style.top = `${top}px`;
	// A page can bring it under the pointer of somebody who clicks on and on.
	const at = [box.left + left, box.top + top, width].join();
	if (at !== mine.at) list.moved();
	mine.at = at;
}

function fillFrom({ kind, only, field }: Place): Promise<boolean> {
	if (only) return fillField(field, only);
	return kind === "newPassword" ? fillNewPassword(field) : fillPage(field);
}

function whatFor(mine: Place): OpenList {
	const { kind, only, field } = mine;
	if (kind === "login") {
		return { type: "open", kind, only, isCode: takesCode(mine) };
	}
	if (kind !== "newPassword")
		return { type: "open", kind, values: offeredValues(kind, field) };
	const { maxLength = -1 } = field as HTMLInputElement;
	return { type: "open", kind, longest: maxLength > 0 ? maxLength : null };
}

async function open(): Promise<void> {
	const mine = place;
	if (mine === undefined || mine.list || mine.isOpening) return;
	mine.isOpening = true;
	mine.isUnwanted = false;
	mine.missed = undefined;
	try {
		const list = await openFrame(whatFor(mine), mine.layer, mine.brightness, {
			height: (px) => {
				mine.height = Math.min(px, HIGHEST_PX);
				arrange(mine);
			},
			fill: () => {
				mine.isUnwanted = true;
				void fillFrom(mine).then(
					// Whoever fills in stands in the last of the fields afterwards.
					(isFilled) => {
						if (place?.field.value) showFilled(place, isFilled);
					},
					() => {},
				);
			},
			closed: (isFieldNext) => {
				// Nobody closed it: what they wrote is nowhere.
				if (mine.hasWritten && !mine.isUnwanted) mine.missed = mine.typed;
				mine.list = undefined;
				mine.height = 0;
				if (!isFieldNext) return;
				mine.isUnwanted = true;
				mine.field.focus();
			},
		});
		// They went on while it was on its way.
		if (place !== mine || mine.isUnwanted) return list.close();
		mine.list = list;
		if (mine.isBehind) list.filter(mine.typed ?? "");
	} catch {
		leave();
	} finally {
		mine.isOpening = false;
		mine.isBehind = false;
	}
}

function leave() {
	if (!place) return;
	const mine = place;
	place = undefined;
	mine.list?.close();
	mine.stop.abort();
	mine.host.remove();
}

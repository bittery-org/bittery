/** Somebody shows Bittery the fields of a login. It says at the top of the page which one comes next. */

import {
	describeShown,
	isTypedIn,
	othersInForm,
	type ShownValue,
} from "../lib/field-detection/shown";
import { brightnessInCorner } from "../lib/ground";
import { fillPage } from "./fill-content";
import { POINT_AT_FIELDS, type PointAtFields } from "./fill-messages";
import { type OpenFrame, openFrame, standOnTop } from "./frame";
import { rememberShown, shownFields } from "./shown-content";

const EDGE_PX = 14;
const WIDTH_PX = 400;
const HEIGHT_PX = 48;

let stop: (() => void) | undefined;

export function pointWhenAsked(): void {
	chrome.runtime.onMessage.addListener((message, _sender, answer) => {
		if (Object(message).type !== POINT_AT_FIELDS) return;
		answer(true);
		void point((message as PointAtFields).values).catch(() => stop?.());
	});
}

async function point(values: readonly ShownValue[]): Promise<void> {
	stop?.();
	const [first] = values;
	if (first === undefined) return;
	const brightness = brightnessInCorner(WIDTH_PX, HEIGHT_PX);
	const { host, layer } = standOnTop();
	layer.style.top = `${EDGE_PX}px`;
	layer.style.right = `${EDGE_PX}px`;
	const width = Math.min(WIDTH_PX, innerWidth - 2 * EDGE_PX);
	layer.style.width = `${width}px`;
	const listening = new AbortController();
	const { signal } = listening;
	let frame: OpenFrame | undefined;
	const mine = () => {
		listening.abort();
		frame?.close();
		host.remove();
		if (stop === mine) stop = undefined;
	};
	stop = mine;

	const fields: Partial<Record<ShownValue, HTMLInputElement>> = {};
	let wanted: ShownValue = first;
	const show = async (input: HTMLInputElement) => {
		const before = fields.userName;
		// Both belong to one form, or Bittery could not say later whether it is still the same.
		if (before && !othersInForm(before).includes(input)) return;
		fields[wanted] = input;
		const next = values[values.indexOf(wanted) + 1];
		if (next && othersInForm(input).length > 0) {
			wanted = next;
			return frame?.point(next);
		}
		listening.abort();
		const form = describeShown(fields);
		if (!form) return mine();
		await rememberShown(form);
		// Two forms on this page look the same. Then nobody can tell later which one it was.
		if (shownFields().length === 0) return mine();
		await fillPage();
		frame?.point("done");
	};
	const what = { type: "open", kind: "point", step: first } as const;
	frame = await openFrame(what, layer, brightness, {
		height: (px) => {
			if (!frame) return;
			frame.element.style.width = `${width}px`;
			frame.element.style.height = `${px}px`;
		},
		closed: mine,
	});
	// Somebody began anew while it was on its way.
	if (stop !== mine) return frame.close();
	document.addEventListener(
		"click",
		(event) => {
			const [target] = event.composedPath();
			if (event.isTrusted && isTypedIn(target)) void show(target).catch(mine);
		},
		{ signal, capture: true },
	);
	document.addEventListener(
		"keydown",
		(event) => {
			if (!event.isTrusted) return;
			if (event.key === "Escape") return mine();
			const [target] = event.composedPath();
			if (event.key !== "Enter" || !isTypedIn(target)) return;
			// Otherwise the page would send its form.
			event.preventDefault();
			event.stopImmediatePropagation();
			if (!event.repeat) void show(target).catch(mine);
		},
		{ signal, capture: true },
	);
}

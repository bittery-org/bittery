/** A frame of the Extension in a website. What is in it neither the page nor this script can read. */

import type { Brightness } from "../lib/ground";
import { onPixelRatio } from "../lib/pixel-ratio";
import { GUEST_RADIUS, guestLook } from "../look/guest";
import {
	type FromListPage,
	type HelloFrame,
	MOVED,
	type OpenList,
	type PointStep,
	type ToListPage,
} from "./list-messages";
import { connectToRuntime, LIST_PAGE, LIST_PORT } from "./wake";

export interface OpenFrame {
	element: HTMLIFrameElement;
	close(): void;
	/** Says what comes next, where somebody shows the fields. */
	point(step: PointStep): void;
	/** Leaves only what has this in it. */
	filter(text: string): void;
	/** Takes the row that is marked, if there is one now. */
	take(): void;
	isMarked(): boolean;
	/** It stands somewhere else now, and whoever is about to press has to look again. */
	moved(): void;
}

interface Hears {
	/** The frame has drawn itself, so high. */
	height(px: number): void;
	fill?(): void;
	/** It is gone, whoever closed it. */
	closed(isFieldNext: boolean): void;
}

/** What is smaller nobody can read. */
const LEAST_PX = { width: 240, height: 72 };

/**
 * How large a frame gets where there is so much room. Below the least it stands over the edge of the
 * window. The browser then says that not all of it is in sight, and no click in it counts.
 */
export const fitInto = (
	room: number,
	wanted: number,
	side: keyof typeof LEAST_PX,
): number => Math.min(wanted, Math.max(room, LEAST_PX[side]));

/**
 * Where something of Bittery has to stand, so that somebody can press it: while a modal dialog is open,
 * nothing outside of it can be reached. With several only the one on top counts, and only that one is found
 * at its own place.
 */
export function placeOnTop(): Element {
	const dialogs = [...document.querySelectorAll("dialog:modal")];
	const onTop = dialogs.find((it) => {
		const { left, top, width, height } = it.getBoundingClientRect();
		const at = document.elementFromPoint(left + width / 2, top + height / 2);
		return it.contains(at);
	});
	return onTop ?? dialogs.at(-1) ?? document.documentElement;
}

/**
 * A layer on top of everything of the page. The page only has the host. The layer is inside of it, where
 * nobody finds it, and because it is on top, nothing that the page does to the host changes how it looks.
 */
export function standOnTop(): { host: HTMLElement; layer: HTMLElement } {
	const host = document.createElement("div");
	host.style.cssText = "all:initial;display:contents;";
	const layer = document.createElement("div");
	layer.popover = "manual";
	layer.style.cssText =
		"all:initial;position:fixed;inset:auto;margin:0;border:0;padding:0;background:none;overflow:visible;";
	host.attachShadow({ mode: "closed" }).append(layer);
	placeOnTop().append(host);
	layer.showPopover();
	// Only a zoom of the page still reaches it. Chrome 127 does not say it yet.
	layer.style.zoom = String(1 / (layer.currentCSSZoom ?? 1));
	return { host, layer };
}

/** Throws when the Extension was updated or removed. This page still has its old scripts then. */
export async function openFrame(
	what: OpenList,
	layer: HTMLElement,
	/** Of the website. `null` takes the setting of Bittery, which this script does not know. */
	brightness: Brightness | null,
	hears: Hears,
): Promise<OpenFrame> {
	const port = await connectToRuntime(LIST_PORT);
	const element = document.createElement("iframe");
	const over = new AbortController();
	const origin = `chrome-extension://${chrome.runtime.id}`;
	let isMarked = false;
	let isDrawn = false;
	const close = (isFieldNext = false) => {
		if (over.signal.aborted) return;
		over.abort();
		port.disconnect();
		element.remove();
		hears.closed(isFieldNext);
	};
	port.onDisconnect.addListener(() => close());
	port.onMessage.addListener((message: ToListPage) => {
		switch (message.type) {
			case "show": {
				element.title = "Bittery";
				// Before it has drawn itself it would be an empty box, as high as the browser makes any frame.
				element.style.cssText = `position:absolute;border:0;color-scheme:normal;background:none;border-radius:${GUEST_RADIUS};box-shadow:${guestLook[brightness ?? "light"].shadow};opacity:0;pointer-events:none;`;
				// Only the Extension itself can read this, whatever the page puts there.
				element.onload = () =>
					element.contentWindow?.postMessage(
						{ id: message.id, brightness } satisfies HelloFrame,
						origin,
					);
				// The address changes with every start of the browser, so that no website can look whether
				// Bittery is there. The page in the frame has the origin of the Extension all the same.
				element.src = chrome.runtime.getURL(LIST_PAGE);
				layer.append(element);
				return;
			}
			case "marked":
				isMarked = message.isMarked;
				return;
			case "height":
				hears.height(Math.max(message.height, 0));
				isDrawn = true;
				element.style.opacity = "";
				element.style.pointerEvents = "";
				return;
			case "fill":
				// It may stand on the other fields, and nothing goes into a field that is covered.
				close();
				return hears.fill?.();
			case "close":
				return close(message.isFieldNext);
		}
	});
	port.postMessage(what satisfies FromListPage);
	const moved = () => {
		if (isDrawn) element.contentWindow?.postMessage(MOVED, origin);
	};
	// What stands at the edge of the window goes with it.
	window.addEventListener("resize", moved, { signal: over.signal });
	const tellRatio = () =>
		port.postMessage({
			type: "ratio",
			ratio: devicePixelRatio,
		} satisfies FromListPage);
	tellRatio();
	onPixelRatio(tellRatio, over.signal);
	return {
		element,
		close,
		point: (step) =>
			port.postMessage({ type: "point", step } satisfies FromListPage),
		filter: (text) =>
			port.postMessage({ type: "filter", text } satisfies FromListPage),
		isMarked: () => isMarked,
		moved,
		take: () => port.postMessage({ type: "take" } satisfies FromListPage),
	};
}

/** A frame of the Extension in a website. What is in it neither the page nor this script can read. */

import type {
	FromListPage,
	OpenList,
	PointStep,
	ToListPage,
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

/** Something in the top layer, where nothing of the page stands above it, and nobody finds the inside. */
export function standOnTop(): { host: HTMLElement; root: ShadowRoot } {
	const host = document.createElement("div");
	host.popover = "manual";
	host.style.cssText =
		"all:initial;position:fixed;inset:auto;margin:0;border:0;padding:0;background:none;overflow:visible;";
	const root = host.attachShadow({ mode: "closed" });
	document.documentElement.append(host);
	host.showPopover();
	return { host, root };
}

/** Throws when the Extension was updated or removed. This page still has its old scripts then. */
export async function openFrame(
	what: OpenList,
	root: ShadowRoot,
	hears: Hears,
): Promise<OpenFrame> {
	const port = await connectToRuntime(LIST_PORT);
	const element = document.createElement("iframe");
	let isOpen = true;
	let isMarked = false;
	const close = (isFieldNext = false) => {
		if (!isOpen) return;
		isOpen = false;
		port.disconnect();
		element.remove();
		hears.closed(isFieldNext);
	};
	port.onDisconnect.addListener(() => close());
	port.onMessage.addListener((message: ToListPage) => {
		switch (message.type) {
			case "show": {
				// The address changes with every start of the browser, so that no website can look whether
				// Bittery is there. The page in the frame has the origin of the Extension all the same.
				const origin = `chrome-extension://${chrome.runtime.id}`;
				element.title = "Bittery";
				// Before it has drawn itself it would be an empty box, as high as the browser makes any frame.
				element.style.cssText =
					"position:absolute;border:0;color-scheme:normal;background:none;border-radius:16px;box-shadow:0 0 0 1px #0000001a,0 8px 28px #0003;opacity:0;pointer-events:none;";
				// Only the Extension itself can read this, whatever the page puts there.
				element.onload = () =>
					element.contentWindow?.postMessage(message.id, origin);
				element.src = chrome.runtime.getURL(LIST_PAGE);
				root.append(element);
				return;
			}
			case "marked":
				isMarked = message.isMarked;
				return;
			case "height":
				hears.height(Math.max(message.height, 0));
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
	return {
		element,
		close,
		point: (step) =>
			port.postMessage({ type: "point", step } satisfies FromListPage),
		filter: (text) =>
			port.postMessage({ type: "filter", text } satisfies FromListPage),
		isMarked: () => isMarked,
		take: () => port.postMessage({ type: "take" } satisfies FromListPage),
	};
}

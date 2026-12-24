/**
 * Shows the list at the field that somebody is in. What is in it stands in a frame of the Extension,
 * so neither the page nor this script can read it or choose for the person.
 */

import { fillPage, pageFields } from "./fill-content";
import type { FillKind } from "./fill-messages";
import type { FromListPage, ToListPage } from "./list-messages";
import { connectToRuntime, LIST_PAGE, LIST_PORT } from "./wake";

const SIGN_PX = 26;
const NARROWEST_PX = 304;
const WIDEST_PX = 384;
const HIGHEST_PX = 344;
const GAP_PX = 6;

/** The b of the word Bittery. */
const SIGN =
	"M0 16.5C0 7.3 5.8 1.5 15 1.5L22.75 1.5L22.75 38.25C28.2 31.95 35.6 28.5 44.25 28.5C64.4 28.5 79 44.3 79 65.5C79 87.9 62.4 103.5 39.5 103.5C16.6 103.5 0 87.9 0 64.5ZM46.055 71.612A13.725 13.725 0 1 0 34.445 71.612L29.99 85.05L50.51 85.05Z";

type Control = HTMLInputElement | HTMLSelectElement;

interface Place {
	field: Control;
	kind: FillKind;
	/** Holds the sign, and the list as long as it is open. */
	host: HTMLElement;
	root: ShadowRoot;
	stop: AbortController;
	list?: { frame: HTMLIFrameElement; port: chrome.runtime.Port };
	height: number;
}

let place: Place | undefined;

export function offerTheList(): void {
	const enter = ({ target, isTrusted }: Event) => {
		// A page that sets the focus itself has asked for nothing.
		if (!isTrusted || !navigator.userActivation.isActive) return;
		if (place?.field === target) return offer();
		if (place !== undefined && target !== place.host) leave();
		const field = pageFields(document).find(({ input }) => input === target);
		if (field === undefined || field.input instanceof HTMLSelectElement) return;
		place = stand(field.input, field.kind);
		offer();
	};
	/** Where something stands already, only the sign or the arrow opens the list. */
	const offer = () => {
		if (place?.field.value === "") void open();
	};
	document.addEventListener("focusin", enter, true);
	// Somebody can click a field that has the focus already.
	document.addEventListener("click", enter, true);
}

/** Puts the sign into the field, in the top layer, where nothing of the page stands above it. */
function stand(field: Control, kind: FillKind): Place {
	const host = document.createElement("div");
	host.popover = "manual";
	host.style.cssText =
		"all:initial;position:fixed;inset:auto;margin:0;border:0;padding:0;background:none;overflow:visible;";
	const root = host.attachShadow({ mode: "closed" });
	const sign = document.createElement("button");
	sign.type = "button";
	sign.tabIndex = -1;
	sign.setAttribute("aria-label", "Bittery");
	sign.style.cssText = `position:absolute;width:${SIGN_PX}px;height:${SIGN_PX}px;padding:0;border:0;border-radius:50%;background:#fff;box-shadow:0 0 0 1px #0002,0 1px 2px #0002;color:#5b3fd0;cursor:pointer;display:grid;place-items:center;`;
	const picture = document.createElementNS("http://www.w3.org/2000/svg", "svg");
	picture.setAttribute("viewBox", "0 0 79 105");
	picture.setAttribute("height", "14");
	picture.setAttribute("fill", "currentColor");
	const path = document.createElementNS("http://www.w3.org/2000/svg", "path");
	path.setAttribute("d", SIGN);
	picture.append(path);
	sign.append(picture);
	root.append(sign);
	document.documentElement.append(host);
	host.showPopover();

	const stop = new AbortController();
	const { signal } = stop;
	const mine: Place = { field, kind, host, root, stop, height: 0 };
	// The field keeps the focus.
	sign.addEventListener("pointerdown", (event) => event.preventDefault());
	sign.addEventListener("click", ({ isTrusted }) => {
		if (!isTrusted) return;
		if (mine.list) close(mine);
		else void open();
	});
	const again = () => arrange(mine);
	const options = { signal, passive: true, capture: true };
	window.addEventListener("scroll", again, options);
	window.addEventListener("resize", again, options);
	const watcher = new ResizeObserver(again);
	watcher.observe(field);
	watcher.observe(document.documentElement);
	signal.addEventListener("abort", () => watcher.disconnect());
	field.addEventListener("keydown", (event) => onKey(mine, event), { signal });
	// Whoever writes knows what they want.
	field.addEventListener("input", () => close(mine), { signal });
	field.addEventListener(
		"blur",
		() =>
			// The focus may have gone into the list.
			setTimeout(() => {
				if (place === mine && document.activeElement !== host) leave();
			}),
		{ signal },
	);
	arrange(mine);
	return mine;
}

function onKey(mine: Place, event: Event) {
	if (!(event instanceof KeyboardEvent) || !event.isTrusted) return;
	if (event.key === "ArrowDown") {
		event.preventDefault();
		// From here on the keys belong to the frame, where no page can press them.
		if (mine.list) mine.list.frame.focus();
		else void open();
	} else if (event.key === "Escape" && mine.list) {
		event.preventDefault();
		event.stopPropagation();
		close(mine);
	}
}

function arrange({ field, host, root, list, height }: Place) {
	if (!field.isConnected) return leave();
	const box = field.getBoundingClientRect();
	host.style.left = `${box.left}px`;
	host.style.top = `${box.top}px`;
	const sign = root.querySelector("button");
	if (sign) {
		sign.style.left = `${box.width - SIGN_PX - 8}px`;
		sign.style.top = `${(box.height - SIGN_PX) / 2}px`;
	}
	if (!list) return;
	const width = Math.min(Math.max(box.width, NARROWEST_PX), WIDEST_PX);
	const isBelow =
		box.bottom + GAP_PX + height <= innerHeight ||
		box.top < innerHeight - box.bottom;
	const left = Math.min(0, innerWidth - box.left - width - GAP_PX);
	list.frame.style.width = `${width}px`;
	list.frame.style.height = `${height}px`;
	list.frame.style.left = `${Math.max(left, -box.left)}px`;
	list.frame.style.top = `${isBelow ? box.height + GAP_PX : -height - GAP_PX}px`;
}

async function open(): Promise<void> {
	const mine = place;
	if (mine === undefined || mine.list) return;
	let port: chrome.runtime.Port;
	try {
		port = await connectToRuntime(LIST_PORT);
	} catch {
		// The Extension was updated or removed. This page still has its old scripts.
		return leave();
	}
	if (place !== mine || mine.list) return port.disconnect();
	const frame = document.createElement("iframe");
	mine.list = { frame, port };
	port.onDisconnect.addListener(() => close(mine));
	port.onMessage.addListener((message: ToListPage) => {
		switch (message.type) {
			case "show": {
				const { origin, href } = new URL(chrome.runtime.getURL(LIST_PAGE));
				frame.title = "Bittery";
				frame.style.cssText =
					"position:absolute;border:0;color-scheme:normal;background:none;border-radius:16px;box-shadow:0 0 0 1px #0000001a,0 8px 28px #0003;";
				// Only the Extension itself can read this, whatever the page puts there.
				frame.onload = () =>
					frame.contentWindow?.postMessage(message.id, origin);
				frame.src = href;
				mine.root.append(frame);
				return arrange(mine);
			}
			case "height":
				mine.height = Math.min(Math.max(message.height, 0), HIGHEST_PX);
				return arrange(mine);
			case "fill":
				return void fillPage().catch(() => {});
			case "close":
				close(mine);
				if (message.isFieldNext) mine.field.focus();
		}
	});
	port.postMessage({ type: "open", kind: mine.kind } satisfies FromListPage);
}

function close(mine: Place) {
	const { list } = mine;
	if (!list) return;
	mine.list = undefined;
	mine.height = 0;
	list.port.disconnect();
	list.frame.remove();
}

function leave() {
	if (!place) return;
	const mine = place;
	place = undefined;
	close(mine);
	mine.stop.abort();
	mine.host.remove();
}

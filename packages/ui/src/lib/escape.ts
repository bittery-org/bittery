import { useEffect, useEffectEvent } from "react";

/** A menu, a dialog or a question. Each closes itself, and what lies below waits. */
export const isLayerOpen = () =>
	document.querySelector("[data-layer]:not([data-closed])") !== null;

const open: (() => void)[] = [];

function onKeyDown(event: KeyboardEvent) {
	if (event.key !== "Escape" || event.isComposing || isLayerOpen()) return;
	const closeLast = open.at(-1);
	if (!closeLast) return;
	event.preventDefault();
	event.stopPropagation();
	closeLast();
}

/** Escape closes what was opened last, nothing else. */
export function useEscape(isOpen: boolean, onEscape: () => void) {
	const close = useEffectEvent(onEscape);
	useEffect(() => {
		if (!isOpen) return;
		const entry = () => close();
		// Before Base UI hears the key, because afterwards nobody knows that a layer was open.
		if (open.push(entry) === 1)
			window.addEventListener("keydown", onKeyDown, true);
		return () => {
			open.splice(open.indexOf(entry), 1);
			if (open.length === 0)
				window.removeEventListener("keydown", onKeyDown, true);
		};
	}, [isOpen]);
}

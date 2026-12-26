import { isLayerOpen } from "@bittery/ui";
import { useEffect, useEffectEvent } from "react";
import { useCopy } from "../items/copying";
import { useItems } from "../items/items-provider";
import { stepsOf } from "../items/steps";

/**
 * ⌘C, ⇧⌘C and ⌥⌘C copy the steps of signing in: of the row with the focus, else of this Item, else of
 * the chosen hit. Whoever has marked text copies the text.
 */
export function useCopyKeys(itemId: string | null) {
	const { listedItems } = useItems();
	const { copyStep } = useCopy();
	const onKeyDown = useEffectEvent((event: KeyboardEvent) => {
		if (event.code !== "KeyC" || !(event.metaKey || event.ctrlKey)) return;
		if (isLayerOpen() || hasMarkedText()) return;
		const meantId =
			document.activeElement?.closest<HTMLElement>("[data-row]")?.dataset.row ??
			itemId ??
			document.querySelector<HTMLElement>("[data-selected]")?.dataset.row;
		const item = listedItems.find(({ id }) => id === meantId);
		if (!item) return;
		const keys = `${event.altKey ? "⌥" : ""}${event.shiftKey ? "⇧" : ""}⌘C`;
		const step = stepsOf(item).find((each) => each.keys === keys);
		if (!step) return;
		event.preventDefault();
		void copyStep(item, step);
	});
	useEffect(() => {
		const listener = (event: KeyboardEvent) => onKeyDown(event);
		addEventListener("keydown", listener);
		return () => removeEventListener("keydown", listener);
	}, []);
}

function hasMarkedText(): boolean {
	const field = document.activeElement;
	if (field instanceof HTMLInputElement || field instanceof HTMLTextAreaElement)
		return field.selectionStart !== field.selectionEnd;
	return getSelection()?.isCollapsed === false;
}

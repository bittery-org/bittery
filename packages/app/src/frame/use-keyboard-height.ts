import { useEffect } from "react";

/** Smaller changes come from the bars of the browser, not from a keyboard. */
const LEAST = 80;

/**
 * The keyboard of a phone lies over the page. `--keyboard` says how high it is, so that the end of a
 * form stays above it, and the field somebody writes in stays in sight.
 */
export function useKeyboardHeight() {
	useEffect(() => {
		const viewport = window.visualViewport;
		if (!viewport) return;
		const root = document.documentElement;
		const measure = () => {
			const height = innerHeight - viewport.height - viewport.offsetTop;
			// Whoever has enlarged the page sees less of it as well.
			const isKeyboard = height > LEAST && viewport.scale < 1.05;
			root.style.setProperty("--keyboard", `${isKeyboard ? height : 0}px`);
			const field = document.activeElement;
			if (isKeyboard && field?.closest("[data-layer], [data-card]"))
				field.scrollIntoView({ block: "center" });
		};
		viewport.addEventListener("resize", measure);
		return () => {
			viewport.removeEventListener("resize", measure);
			root.style.removeProperty("--keyboard");
		};
	}, []);
}

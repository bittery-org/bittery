import { getCurrentWindow } from "@tauri-apps/api/window";

const isMac = navigator.userAgent.includes("Mac");

/** Whatever answers a click itself. */
const ANSWERS =
	"a, button, input, textarea, select, label, [role], [contenteditable], [data-layer]";

/**
 * On a Mac the window has no bar of its own, so the top of every page moves it. That is the header of
 * the app, and the empty strip above the pages before it.
 */
export function makeTopDragWindow() {
	if (!isMac) return;
	document.documentElement.classList.add("has-window-buttons");
	document.addEventListener("mousedown", (event) => {
		const { target, button, clientY, detail } = event;
		if (button !== 0 || clientY > topOfPage() || !(target instanceof Element))
			return;
		// The header itself has a role, but nothing happens when somebody clicks it.
		const answering = target.closest(ANSWERS);
		if (answering && !answering.matches("header, nav, main")) return;
		event.preventDefault();
		const window = getCurrentWindow();
		// Like every other window: twice makes it large, and small again.
		void (detail === 2 ? window.toggleMaximize() : window.startDragging());
	});
}

function topOfPage(): number {
	const rem = Number.parseFloat(
		getComputedStyle(document.documentElement).fontSize,
	);
	const top = getComputedStyle(document.documentElement).getPropertyValue(
		"--frame-top",
	);
	return Number.parseFloat(top) * rem;
}

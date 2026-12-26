import { round } from "./films/film";
import { all, one } from "./site";

// The same handwriting as in the app: the text of a button rolls over like after copying, and a plate follows the pointer
// through the header like the selection through a list.

for (const link of all("a.button, .more-link a, .footer-links a"))
	for (const node of [...link.childNodes]) {
		const text = node.nodeType === Node.TEXT_NODE && node.nodeValue?.trim();
		if (!text) continue;
		const rollover = document.createElement("span");
		rollover.className = "rollover";
		const [shown, hidden] = [0, 1].map(() => document.createElement("span"));
		shown.textContent = hidden.textContent = text;
		hidden.setAttribute("aria-hidden", "true");
		rollover.append(shown, hidden);
		node.replaceWith(rollover);
	}

const nav = one(".header-nav");
const trail = document.createElement("i");
trail.className = "trail";
trail.setAttribute("aria-hidden", "true");
nav.prepend(trail);
let isShown = false;
nav.addEventListener("pointerover", (e) => {
	const link = (e.target as Element).closest("a");
	if (!link || e.pointerType !== "mouse") return;
	const outer = nav.getBoundingClientRect();
	const inner = link.getBoundingClientRect();
	// It appears where the pointer is and only moves from there.
	if (!isShown) trail.style.transition = "none";
	trail.style.clipPath = `inset(5px ${round(outer.right - inner.right)}px 5px ${round(inner.left - outer.left)}px round 99px)`;
	if (!isShown) {
		void trail.offsetWidth;
		trail.style.transition = "";
	}
	trail.style.opacity = "1";
	isShown = true;
});
nav.addEventListener("pointerleave", () => {
	trail.style.opacity = "0";
	isShown = false;
});

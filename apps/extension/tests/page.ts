import { JSDOM } from "jsdom";

const { window } = new JSDOM("", { url: "https://example.com/" });

for (const name of [
	"document",
	"location",
	"HTMLElement",
	"HTMLInputElement",
	"HTMLSelectElement",
	"MutationObserver",
	"ShadowRoot",
	"Event",
	"getComputedStyle",
] as const) {
	Object.defineProperty(globalThis, name, {
		configurable: true,
		value: window[name],
	});
}
Object.assign(globalThis, { window });

// jsdom has no layout. The pages set sizes and places only in their style attributes.
window.Element.prototype.getBoundingClientRect = function (this: Element) {
	const { width, height, left } = (this as HTMLElement).style;
	const size = (value: string) => (value ? Number.parseFloat(value) : 100);
	const x = Number.parseFloat(left || "0");
	return new window.DOMRect(x, 0, size(width), size(height)) as DOMRect;
};

/** How often somebody asked for one, because that is what takes a browser its time. */
export const styles = { asked: 0 };

// Nor does it know that `overflow` stands for both directions.
const styleOf = window.getComputedStyle.bind(window);
Object.defineProperty(globalThis, "getComputedStyle", {
	configurable: true,
	value: (element: Element) => {
		styles.asked += 1;
		const style = styleOf(element);
		if (style.overflow !== "visible")
			style.overflowX = style.overflowY = style.overflow;
		return style;
	},
});

export function openPage(html: string): void {
	window.document.body.innerHTML = html;
}

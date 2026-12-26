/** Whether a piece of Bittery on a website is light or dark. What somebody sees there counts, not what the page says. */

export type Brightness = "light" | "dark";

/** Nobody can say from outside what is in them. */
const PICTURES = "img, video, canvas, svg, picture, iframe, object, embed";
/** Filters that make something lighter or darker. A shadow or a blur does not. */
const CHANGES_ALL = /invert|brightness|contrast|opacity|url/;
/** From 0 to 100, as bright as people see it. In between, like on a strong red, both would do. */
const DARK_UP_TO = 40;
const LIGHT_FROM = 60;

/** Red, green and blue from 0 to 255, and how much of it covers what is below. */
type Color = readonly [number, number, number, number];

/** At the most of these places in the window. `null` when it is not clear, and then the setting of Bittery counts. */
export function brightnessAt(
	places: readonly (readonly [x: number, y: number])[],
): Brightness | null {
	const seen = places.map(([x, y]) => lookAt(x, y));
	const light = seen.filter((it) => it === "light").length;
	const dark = seen.filter((it) => it === "dark").length;
	return light === dark ? null : light > dark ? "light" : "dark";
}

/** On all sides of a field, and a little below it, where the list opens. The field itself may look different. */
export function brightnessAround({
	left,
	right,
	top,
	bottom,
}: Pick<DOMRect, "left" | "right" | "top" | "bottom">): Brightness | null {
	const [x, y] = [(left + right) / 2, (top + bottom) / 2];
	return brightnessAt([
		[left - 8, y],
		[right + 8, y],
		[x, top - 8],
		[x, bottom + 8],
		[x, bottom + 48],
	]);
}

/** Where a card stands: at the right edge of the window, at the top. */
export function brightnessInCorner(
	width: number,
	height: number,
): Brightness | null {
	const across = [0.1, 0.5, 0.9].map((part) => innerWidth - width * part);
	return brightnessAt(
		[0.15, 0.5, 0.9].flatMap((part) =>
			across.map((x) => [Math.max(x, 1), height * part] as const),
		),
	);
}

function lookAt(x: number, y: number): Brightness | null {
	const found = document.elementsFromPoint(x, y);
	if (found.length === 0) return null;
	/** What covers the rest, from the top down. */
	const layers: Color[] = [];
	// The ground of the body lies below the whole page, however small the body is.
	for (const element of new Set([...found, document.body])) {
		if (!element) continue;
		const color = groundOf(element, x, y);
		if (color === null) return null;
		layers.push(color);
		if (color[3] === 1) return brightnessOf(layers);
	}
	return brightnessOf([...layers, canvas()]);
}

/** `null` when there is a picture, or something changes all the colours in it at once. */
function groundOf(element: Element, x: number, y: number): Color | null {
	const { left, right, top, bottom } = element.getBoundingClientRect();
	const isRoot =
		element === document.body || element === document.documentElement;
	// Behind a dialog it is found as well.
	if (!isRoot && (x < left || x > right || y < top || y > bottom))
		return NOTHING;
	const { backgroundColor, backgroundImage } = getComputedStyle(element);
	let isClear = true;
	for (let it: Element | null = element; it; it = it.parentElement) {
		const { opacity, filter } = getComputedStyle(it);
		if (opacity === "0") return NOTHING;
		if (Number(opacity || 1) < 1 || CHANGES_ALL.test(filter)) isClear = false;
	}
	const hasPicture = backgroundImage !== "" && backgroundImage !== "none";
	if (!isClear || hasPicture || element.matches(PICTURES)) return null;
	return read(backgroundColor);
}

const NOTHING: Color = [0, 0, 0, 0];

/** What the browser paints where the page paints nothing. */
function canvas(): Color {
	const own = getComputedStyle(document.documentElement).colorScheme;
	const meta = document.querySelector<HTMLMetaElement>(
		"meta[name=color-scheme]",
	);
	const schemes = !own || own === "normal" ? (meta?.content ?? "") : own;
	const isDark =
		schemes.includes("dark") &&
		(!schemes.includes("light") ||
			matchMedia("(prefers-color-scheme: dark)").matches);
	return isDark ? [18, 18, 18, 1] : [255, 255, 255, 1];
}

function brightnessOf(layers: readonly Color[]): Brightness | null {
	const [red, green, blue] = layers.reduceRight<readonly number[]>(
		(below, [r, g, b, alpha]) =>
			[r, g, b].map(
				(part, at) => part * alpha + (below[at] ?? 0) * (1 - alpha),
			),
		[255, 255, 255],
	);
	const [r = 0, g = 0, b = 0] = [red, green, blue].map((part = 0) => {
		const share = part / 255;
		return share <= 0.04045 ? share / 12.92 : ((share + 0.055) / 1.055) ** 2.4;
	});
	const light = 0.2126 * r + 0.7152 * g + 0.0722 * b;
	const seen = light <= 0.008856 ? light * 903.3 : 116 * Math.cbrt(light) - 16;
	return seen <= DARK_UP_TO ? "dark" : seen >= LIGHT_FROM ? "light" : null;
}

/** The browser writes older colours as `rgb()`, and turns all others into pixels. */
function read(color: string): Color | null {
	const parts = /^rgba?\(([^)]+)\)$/.exec(color)?.[1]?.split(/[\s,/]+/);
	if (parts) {
		const [r = 0, g = 0, b = 0, alpha = 1] = parts.map(Number);
		return [r, g, b, alpha];
	}
	const context = new OffscreenCanvas(1, 1).getContext("2d");
	if (!context) return null;
	context.fillStyle = color;
	context.fillRect(0, 0, 1, 1);
	const [r = 0, g = 0, b = 0, alpha = 0] = context.getImageData(
		0,
		0,
		1,
		1,
	).data;
	return [r, g, b, alpha / 255];
}

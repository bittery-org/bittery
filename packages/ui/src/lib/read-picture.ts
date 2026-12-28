import { useEffect, useState } from "react";

/** What is in the picture of a service, and how a tile shows it best. */
export interface PictureLook {
	/**
	 * `own` brings its own square and fills the tile. A `mark` lies on a ground in its own colour,
	 * `dark` and `light` marks have no colour and follow the theme.
	 */
	kind: "own" | "mark" | "dark" | "light";
	/** A bright square of its own, which would dazzle in the dark. */
	isPale: boolean;
	hue: number;
	/** How strongly the ground takes the hue. Nothing if the mark has many colours. */
	tint: number;
	/** Width and place inside the tile, from 0 to 1. */
	size: number;
	left: number;
	top: number;
	/** How much brighter a deep colour has to be on a dark tile. */
	brightness: number;
}

/** What a page needs to show a picture. */
export interface ReadPicture {
	/** The picture itself, so that no row asks the Server for it again. */
	src: string;
	/** Nothing if hardly anything of it can be seen. */
	look: PictureLook | null;
}

const SIDE = 48;
/** The largest tile that a small picture still fills without getting blurred. */
const SHOWN_AT = 28;
/** Larger than any place that shows one, also on a sharp screen. */
const LONGEST_SIDE = 256;

/**
 * Only here, in the memory of the page. The addresses name the websites that somebody has a login for, so the
 * Server forbids the browser to write them down.
 */
const pictures = new Map<string, Promise<ReadPicture | null>>();
const known = new Map<string, ReadPicture | null>();

/** Loads and reads a picture once. `null` means there is none, or nobody may look at it. */
function readPicture(url: string): Promise<ReadPicture | null> {
	const before = pictures.get(url);
	if (before) return before;
	const picture = load(url)
		.then((image) => ({ src: contentOf(image), look: lookOf(image) }))
		// Another website may have it and not let anybody look at it. It can still be shown.
		.catch(() => (isElsewhere(url) ? { src: url, look: null } : null));
	pictures.set(url, picture);
	void picture.then((read) => {
		// It may have been forgotten while it was on its way.
		if (pictures.get(url) === picture) known.set(url, read);
	});
	return picture;
}

/** After a Lock nothing here tells any more which websites were in the list. */
export function forgetPictures(): void {
	pictures.clear();
	known.clear();
}

/** A picture that is known already is there at once, so that a row that comes back does not blink. */
export function usePicture(url: string | null | undefined): ReadPicture | null {
	const [read, setRead] = useState<{
		url: string;
		picture: ReadPicture | null;
	}>();
	const isKnown = !url || known.has(url);
	useEffect(() => {
		if (!url || isKnown) return;
		let isShown = true;
		void readPicture(url).then(
			(picture) => isShown && setRead({ url, picture }),
		);
		return () => {
			isShown = false;
		};
	}, [url, isKnown]);
	if (!url) return null;
	return known.get(url) ?? (read?.url === url ? read.picture : null);
}

const isElsewhere = (url: string) =>
	url.startsWith("https:") && new URL(url).origin !== location.origin;

function load(url: string): Promise<HTMLImageElement> {
	return new Promise((resolve, reject) => {
		const image = new Image();
		image.crossOrigin = "anonymous";
		image.onload = () => resolve(image);
		image.onerror = reject;
		image.src = url;
	});
}

function contentOf(image: HTMLImageElement): string {
	// A drawing can come without a size of its own.
	const width = image.naturalWidth || LONGEST_SIDE;
	const height = image.naturalHeight || LONGEST_SIDE;
	const scale = Math.min(1, LONGEST_SIDE / Math.max(width, height));
	const canvas = document.createElement("canvas");
	canvas.width = Math.max(1, Math.round(width * scale));
	canvas.height = Math.max(1, Math.round(height * scale));
	const context = canvas.getContext("2d");
	if (!context) throw new Error("Nothing can be drawn here.");
	context.drawImage(image, 0, 0, canvas.width, canvas.height);
	return canvas.toDataURL();
}

function lookOf(image: HTMLImageElement): PictureLook | null {
	const canvas = document.createElement("canvas");
	canvas.width = SIDE;
	canvas.height = SIDE;
	const context = canvas.getContext("2d", { willReadFrequently: true });
	if (!context) return null;
	context.drawImage(image, 0, 0, SIDE, SIDE);
	return lookOfPixels(
		context.getImageData(0, 0, SIDE, SIDE).data,
		image.naturalWidth,
	);
}

/** `pixels` is a square of 48, RGBA. Exported for its test. */
function lookOfPixels(
	pixels: Uint8ClampedArray,
	originalWidth: number,
): PictureLook | null {
	const alphaAt = (x: number, y: number) => pixels[(y * SIDE + x) * 4 + 3] ?? 0;
	let left = SIDE;
	let top = SIDE;
	let right = 0;
	let bottom = 0;
	let count = 0;
	let light = 0;
	let colour = 0;
	let hueX = 0;
	let hueY = 0;
	for (let y = 0; y < SIDE; y++)
		for (let x = 0; x < SIDE; x++) {
			if (alphaAt(x, y) < 40) continue;
			const at = (y * SIDE + x) * 4;
			const [r = 0, g = 0, b = 0] = pixels.subarray(at, at + 3);
			const high = Math.max(r, g, b);
			const chroma = high - Math.min(r, g, b);
			const angle = chroma === 0 ? 0 : hueAngle(r, g, b, high, chroma);
			left = Math.min(left, x);
			right = Math.max(right, x + 1);
			top = Math.min(top, y);
			bottom = Math.max(bottom, y + 1);
			count++;
			light += r * 0.3 + g * 0.59 + b * 0.11;
			colour += chroma;
			hueX += Math.cos(angle) * chroma;
			hueY += Math.sin(angle) * chroma;
		}
	if (count === 0) return null;
	light /= count;
	const averageColour = colour / count;
	const width = right - left;
	const height = bottom - top;
	const middle = SIDE / 2;
	const fillsSquare =
		width > SIDE * 0.94 &&
		height > SIDE * 0.94 &&
		[
			[middle, 1],
			[1, middle],
			[middle, SIDE - 2],
			[SIDE - 2, middle],
			[5, 5],
			[SIDE - 6, 5],
		].every(([x = 0, y = 0]) => alphaAt(x, y) > 200);
	const kind = fillsSquare
		? "own"
		: averageColour < 26 && light < 90
			? "dark"
			: averageColour < 26 && light > 190
				? "light"
				: "mark";
	// Marks get one optical size: long ones may be wider, small pictures never grow beyond their pixels.
	const wanted =
		width / height > 1.7 ? 0.74 : count / (width * height) > 0.74 ? 0.66 : 0.6;
	const size = fillsSquare
		? 1.02
		: Math.min(
				(wanted * SIDE) / Math.max(width, height),
				originalWidth / SHOWN_AT,
			);
	const hasOneHue = Math.hypot(hueX, hueY) / Math.max(1, colour) > 0.8;
	return {
		kind,
		isPale: fillsSquare && light > 205,
		// The hue wheel of OKLCH starts about 30 degrees later.
		hue: Math.round(((Math.atan2(hueY, hueX) * 180) / Math.PI + 390) % 360),
		tint: hasOneHue ? 0.02 : 0,
		size,
		left: 0.5 - ((left + right) / 2 / SIDE) * size,
		top: 0.5 - ((top + bottom) / 2 / SIDE) * size,
		brightness: kind === "mark" && light < 112 ? Math.min(3, 138 / light) : 1,
	};
}

function hueAngle(
	r: number,
	g: number,
	b: number,
	high: number,
	chroma: number,
): number {
	const sixth =
		high === r
			? ((g - b) / chroma + 6) % 6
			: high === g
				? (b - r) / chroma + 2
				: (r - g) / chroma + 4;
	return (sixth * Math.PI) / 3;
}

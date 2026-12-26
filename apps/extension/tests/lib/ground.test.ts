import { afterEach, expect, test } from "bun:test";
import { brightnessAround, brightnessAt } from "../../src/lib/ground";
import { openPage } from "../page";

let prefersDark = false;
/** jsdom has no layout. The test says what lies at every place, the uppermost first. */
let stack: string[] = [];
document.elementsFromPoint = () => [
	...stack.flatMap((it) => document.querySelector(it) ?? []),
	document.documentElement,
];
Object.assign(globalThis, {
	matchMedia: () => ({ matches: prefersDark }),
});

afterEach(() => {
	document.documentElement.removeAttribute("style");
	document.body.removeAttribute("style");
	document.head.innerHTML = "";
	prefersDark = false;
});

const HERE = [[10, 10]] as const;

/** Each one lies on the ones after it. */
function on(...grounds: string[]) {
	openPage(
		grounds
			.map(
				(style, at) => `<div id="g${at}" style="width:100px;${style}"></div>`,
			)
			.join(""),
	);
	stack = grounds.map((_, at) => `#g${at}`);
	return brightnessAt(HERE);
}

test("what covers the page decides, and not what lies below it", () => {
	expect(on("background-color:#fff", "background-color:#000")).toBe("light");
	expect(on("background-color:#101418", "background-color:#fff")).toBe("dark");
	document.body.style.backgroundColor = "#101418";
	expect(on("")).toBe("dark");
	expect(on()).toBe("dark");
});

test("a page that paints nothing is white, or as dark as the browser makes it", () => {
	expect(on("")).toBe("light");
	document.documentElement.style.colorScheme = "dark";
	expect(on("")).toBe("dark");
	document.documentElement.style.colorScheme = "light dark";
	expect(on("")).toBe("light");
	prefersDark = true;
	expect(on("")).toBe("dark");
	document.documentElement.removeAttribute("style");
	document.head.innerHTML = `<meta name="color-scheme" content="dark light">`;
	expect(on("")).toBe("dark");
	// It says dark, and is white all the same.
	expect(on("background-color:#fff")).toBe("light");
});

test("what is see-through counts as much as it covers", () => {
	const veil = "background-color:rgba(0,0,0,0.05)";
	expect(on(veil, "background-color:#fff")).toBe("light");
	expect(on("background-color:rgba(0,0,0,0.85)", "background-color:#fff")).toBe(
		"dark",
	);
	expect(on("background-color:#000;opacity:0", "background-color:#fff")).toBe(
		"light",
	);
});

test("on a picture, on a strong colour and where colours are turned around it is not clear", () => {
	const white = "background-color:#fff";
	expect(on("background-image:url(sea.jpg)", white)).toBeNull();
	expect(on("background-image:linear-gradient(#000,#fff)", white)).toBeNull();
	expect(on("background-color:#ff0000", white)).toBeNull();
	expect(on("background-color:#ffd400")).toBe("light");
	const black = "background-color:#000";
	expect(on(`${black};filter:opacity(0.4)`, white)).toBeNull();
	expect(on(`${black};filter:drop-shadow(0 1px 2px #000)`, white)).toBe("dark");
	document.documentElement.style.filter = "invert(1) hue-rotate(180deg)";
	expect(on(white)).toBeNull();
});

test("what is half see-through as a whole is not clear, however many layers it has", () => {
	openPage(
		`<div id="g0" style="width:100px;background-color:#000;opacity:0.4"><p id="g1" style="width:100px;background-color:#000"></p></div>`,
	);
	stack = ["#g1", "#g0"];
	document.body.style.backgroundColor = "#fff";
	expect(brightnessAt(HERE)).toBeNull();
});

test("around a field most of the places decide", () => {
	openPage(
		`<div id="a" style="background-color:#000;width:900px"></div><div id="b" style="background-color:#fff;width:900px"></div>`,
	);
	const at: Record<string, string> = {};
	document.elementsFromPoint = (x, y) => {
		const it = document.querySelector(at[`${x} ${y}`] ?? "#a");
		return it ? [it] : [];
	};
	const field = { left: 20, right: 60, top: 20, bottom: 40 };
	expect(brightnessAround(field)).toBe("dark");
	Object.assign(at, { "12 30": "#b", "68 30": "#b" });
	expect(brightnessAround(field)).toBe("dark");
	Object.assign(at, { "40 12": "#b" });
	expect(brightnessAround(field)).toBe("light");
	// Outside of the window there is nothing to see.
	document.elementsFromPoint = () => [];
	expect(brightnessAround(field)).toBeNull();
});

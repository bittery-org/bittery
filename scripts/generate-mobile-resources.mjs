/**
 * Writes what the native apps share with the Web: texts, design tokens, signs and fonts. Gradle calls it
 * and puts the result into the build folder, so nothing of it is in Git.
 *
 *     node scripts/generate-mobile-resources.mjs <folder for res> <folder for Kotlin> <Kotlin sources>
 */
import { mkdir, readdir, readFile, rm, writeFile } from "node:fs/promises";
import { createRequire } from "node:module";
import path from "node:path";
import { fileURLToPath, pathToFileURL } from "node:url";

export const root = path.resolve(
	path.dirname(fileURLToPath(import.meta.url)),
	"..",
);
export const ui = path.join(root, "packages/ui");
export const uiRequire = createRequire(path.join(ui, "package.json"));

/* Texts */

const PLACEHOLDER = /\{(\w+)\}/g;

export const placeholders = (text) => [
	...new Set([...text.matchAll(PLACEHOLDER)].map(([, name]) => name)),
];

/** The order of the English text counts for every language, because Kotlin passes values by position. */
export function androidText(text, order) {
	const hasValues = order.length > 0;
	const escaped = text
		.replaceAll("\\", "\\\\")
		.replaceAll("&", "&amp;")
		.replaceAll("<", "&lt;")
		.replaceAll("'", "\\'")
		.replaceAll('"', '\\"')
		.replaceAll("\n", "\\n")
		.replace(/^[@?]/, "\\$&")
		.replaceAll("%", hasValues ? "%%" : "%")
		.replace(PLACEHOLDER, (_, name) => `%${order.indexOf(name) + 1}$s`);
	return /^\s|\s$|\s{2}/.test(escaped) ? `"${escaped}"` : escaped;
}

export function stringsXml(messages, english) {
	const lines = Object.entries(english)
		// Names of the browser extension, which Chrome reads itself.
		.filter(([key]) => !key.startsWith("MSG_"))
		.map(([key, original]) => {
			const order = placeholders(original);
			const attribute = order.length > 0 ? "" : ' formatted="false"';
			return `\t<string name="${key}"${attribute}>${androidText(messages[key], order)}</string>`;
		});
	return `<?xml version="1.0" encoding="utf-8"?>\n<resources>\n${lines.join("\n")}\n</resources>\n`;
}

/* Tokens */

function splitOutside(text, separator) {
	const parts = [""];
	let depth = 0;
	for (const character of text) {
		if (character === "(") depth++;
		if (character === ")") depth--;
		if (depth === 0 && separator.test(character)) parts.push("");
		else parts[parts.length - 1] += character;
	}
	return parts.map((part) => part.trim()).filter(Boolean);
}

function block(css, start) {
	const at = css.indexOf(start);
	if (at < 0) throw new Error(`tokens.css has no "${start}"`);
	const open = css.indexOf("{", at + start.length - 1);
	let depth = 0;
	for (let index = open; index < css.length; index++) {
		if (css[index] === "{") depth++;
		if (css[index] === "}" && --depth === 0) return css.slice(open + 1, index);
	}
	throw new Error(`"${start}" does not end`);
}

function declarations(text) {
	const values = {};
	for (const line of splitOutside(
		text.replace(/@keyframes[\s\S]*$/, ""),
		/;/,
	)) {
		const [, name, value] = /^--([\w-]+):\s*([\s\S]+)$/.exec(line) ?? [];
		if (name)
			values[name] = value
				.replace(/\s+/g, " ")
				.replace(/\( | (?=\))/g, (space) => space.trim())
				.trim();
	}
	return values;
}

/** A size or a shadow can be another one by its name. A colour keeps the name, because Kotlin and Swift mix it. */
function written(values) {
	const read = (value) =>
		value.replace(/var\(--((?:text|spacing|shadow)-[\w-]+)\)/g, (_, name) =>
			read(values[name]),
		);
	return Object.fromEntries(
		Object.entries(values).map(([name, value]) => [name, read(value)]),
	);
}

export function readTokens(source) {
	const css = source.replace(/\/\*[\s\S]*?\*\//g, "");
	const light = declarations(block(css, ":root,\n.light {"));
	const phone = block(block(css, "@media (width <= 44rem) {"), ":root {");
	return {
		sizes: written({
			...declarations(block(css, "@theme static {")),
			...declarations(phone),
		}),
		light: written(light),
		dark: written({ ...light, ...declarations(block(css, "\n.dark {")) }),
	};
}

export const camel = (name) =>
	name.replace(/-(\w)/g, (_, letter) => letter.toUpperCase());
const float = (value) => `${Number(value)}f`;
export const pixels = (value) =>
	Number.parseFloat(value) * (value.endsWith("rem") ? 16 : 1);
const dp = (value) => `${pixels(value)}.dp`;

/** How Kotlin writes what the look is made of. */
const kotlinPen = {
	number: float,
	length: dp,
	clear: "Color.Transparent",
	mix: (one, other, part) => `lerp(${one}, ${other}, ${float(part)})`,
	noLayers: "emptyList()",
	layer: (isInner, lengths, tint) =>
		`Layer(${[isInner, ...lengths, tint].join(", ")})`,
	layers: (layers) => `listOf(\n\t\t${layers.join(",\n\t\t")},\n\t)`,
	ground: (top, bottom, height) =>
		`Ground(${top}, ${bottom}, ${height ?? "null"})`,
	type: { color: "Color", layers: "List<Layer>", ground: "Ground" },
};

function color(value, look, pen) {
	const known = /^var\(--([\w-]+)\)$/.exec(value);
	if (known) return color(look[known[1]], look, pen);
	if (value === "transparent") return pen.clear;
	const mix = /^color-mix\(in okl(?:ab|ch), ?(.+)\)$/.exec(value);
	if (mix) {
		const [first, second] = splitOutside(mix[1], /,/);
		const [, other, part] = /^(.+) ([\d.]+)%$/.exec(second);
		return pen.mix(
			color(first, look, pen),
			color(other, look, pen),
			part / 100,
		);
	}
	const written = /^oklch\((.+)\)$/.exec(
		value.replace(/var\(--([\w-]+)\)/g, (_, name) => look[name]),
	);
	if (!written) throw new Error(`Not a colour: ${value}`);
	const [lch, alpha] = written[1].split("/").map((part) => part.trim());
	const parts = [...lch.split(/\s+/), ...(alpha ? [alpha] : [])];
	return `oklch(${parts.map(pen.number).join(", ")})`;
}

function shadows(value, look, pen) {
	if (value === "none") return pen.noLayers;
	const layers = splitOutside(value, /,/).map((layer) => {
		const parts = splitOutside(layer, /\s/);
		const isInner = parts[0] === "inset";
		const [x, y, blur = "0", spread = "0"] = parts.slice(isInner ? 1 : 0, -1);
		return pen.layer(
			isInner,
			[x, y, blur, spread].map(pen.length),
			color(parts.at(-1), look, pen),
		);
	});
	return pen.layers(layers);
}

function gradient(value, look, pen) {
	const [top, bottom] = splitOutside(
		/^linear-gradient\(([\s\S]+)\)$/.exec(value)[1],
		/,/,
	).map((part) => splitOutside(part, /\s/));
	return pen.ground(
		color(top[0], look, pen),
		color(bottom[0], look, pen),
		bottom[1] && pen.length(bottom[1]),
	);
}

const groups = [
	["color-", "color", color],
	["shadow-", "layers", shadows],
	["background-image-", "ground", gradient],
];

/** Every colour, shadow and ground of one look, in the language of the pen. */
export function look(values, pen) {
	return groups.flatMap(([prefix, kind, write]) =>
		Object.entries(values)
			.filter(([name]) => name.startsWith(prefix))
			.map(([name, value]) => ({
				name: camel(name.slice(kind === "layers" ? 0 : prefix.length)),
				type: pen.type[kind],
				value: write(value, values, pen),
			})),
	);
}

export function tokensKt(source) {
	const { sizes, light, dark } = readTokens(source);
	const sized = (prefix, write) =>
		Object.entries(sizes)
			.filter(([name]) => name.startsWith(prefix))
			.map(
				([name, value]) =>
					`\tval ${camel(name.replace(/^(font|transition)-/, ""))} = ${write(value)}`,
			)
			.join("\n");
	const instance = (name, values) =>
		`val ${name} = Look(\n\tisDark = ${name === "DarkLook"},\n${look(
			values,
			kotlinPen,
		)
			.map((entry) => `\t${entry.name} = ${entry.value},`)
			.join("\n")}\n)`;
	const curve = /cubic-bezier\(([^)]+)\)/.exec(sizes["ease-move"])[1];
	return `// Generated from packages/ui/src/tokens.css. Do not edit.
package com.bittery.mobile.ui.theme

import androidx.compose.animation.core.CubicBezierEasing
import androidx.compose.ui.graphics.Color
import androidx.compose.ui.graphics.lerp
import androidx.compose.ui.text.font.FontWeight
import androidx.compose.ui.unit.dp
import androidx.compose.ui.unit.em
import androidx.compose.ui.unit.sp

/** What a phone has, also where the Web has other values for a wide window. */
object Sizes {
${sized("text-", (value) => `${pixels(value)}.sp`)}
${sized("tracking-", (value) => `(${Number.parseFloat(value)}).em`)}
${sized("font-weight-", (value) => `FontWeight(${value})`)}
${sized("spacing-", dp)}
	val radiusBox = ${dp(sizes["radius-box"])}
	val radiusIn = ${dp(sizes["radius-in"])}
	const val radiusMarkPercent = ${Number.parseInt(sizes["radius-mark"], 10)}
	const val durationFast = ${Number.parseInt(sizes["transition-duration-fast"], 10)}
	const val durationSlow = ${Number.parseInt(sizes["transition-duration-slow"], 10)}
	val easeMove = CubicBezierEasing(${curve
		.split(",")
		.map((part) => float(part.trim()))
		.join(", ")})
}

class Look(
\tval isDark: Boolean,
${look(light, kotlinPen)
	.map(({ name, type }) => `\tval ${name}: ${type},`)
	.join("\n")}
) {
	val tags = listOf(${Object.keys(light)
		.filter((name) => name.startsWith("color-tag-"))
		.map((name) => camel(name.slice(6)))
		.join(", ")})
}

${instance("LightLook", light)}

${instance("DarkLook", dark)}
`;
}

/* Signs */

const number = (value) => Number(value ?? 0);

/** Every shape as a path, because a vector drawable knows nothing else. */
export function shapePath(tag, a) {
	switch (tag) {
		case "path":
			return a.d;
		case "circle":
		case "ellipse": {
			const [x, y] = [number(a.cx), number(a.cy)];
			const [rx, ry] = [number(a.rx ?? a.r), number(a.ry ?? a.r)];
			return `M${x - rx} ${y}a${rx} ${ry} 0 1 0 ${2 * rx} 0a${rx} ${ry} 0 1 0 ${-2 * rx} 0z`;
		}
		case "line":
			return `M${a.x1} ${a.y1}L${a.x2} ${a.y2}`;
		case "polyline":
		case "polygon":
			return `M${a.points.trim()}${tag === "polygon" ? "z" : ""}`;
		case "rect": {
			const [x, y, w, h] = [a.x, a.y, a.width, a.height].map(number);
			const r = number(a.rx ?? a.ry);
			if (r === 0) return `M${x} ${y}h${w}v${h}h${-w}z`;
			const corner = (dx, dy) => `a${r} ${r} 0 0 1 ${dx} ${dy}`;
			return `M${x + r} ${y}h${w - 2 * r}${corner(r, r)}v${h - 2 * r}${corner(-r, r)}h${2 * r - w}${corner(-r, -r)}v${2 * r - h}${corner(r, -r)}z`;
		}
		default:
			throw new Error(`A sign has an unknown shape: ${tag}`);
	}
}

const vector = (width, height, body, size = [width, height]) =>
	`<vector xmlns:android="http://schemas.android.com/apk/res/android" android:width="${size[0]}dp" android:height="${size[1]}dp" android:viewportWidth="${width}" android:viewportHeight="${height}">\n${body}\n</vector>\n`;

const filled = (d, tint = "#000") =>
	`\t<path android:fillColor="${tint}" android:pathData="${d}"/>`;

export function signXml(nodes) {
	const stroke =
		'android:strokeColor="#000" android:strokeWidth="1.75" android:strokeLineCap="round" android:strokeLineJoin="round"';
	return vector(
		24,
		24,
		nodes
			.map(([tag, attributes]) => {
				const fill =
					attributes.fill === "currentColor" ? 'android:fillColor="#000" ' : "";
				return `\t<path ${fill}${stroke} android:pathData="${shapePath(tag, attributes)}"/>`;
			})
			.join("\n"),
	);
}

/** The signs that the Kotlin sources name, as `R.drawable.lucide_key_round`. */
async function usedSigns(sources) {
	const files = await readdir(sources, { recursive: true });
	const texts = await Promise.all(
		files
			.filter((file) => file.endsWith(".kt"))
			.map((file) => readFile(path.join(sources, file), "utf8")),
	);
	const names = texts.join("\n").matchAll(/R\.drawable\.lucide_(\w+)/g);
	return [...new Set([...names].map(([, name]) => name))].sort();
}

const icons = path.join(
	path.dirname(uiRequire.resolve("lucide-react/package.json")),
	"dist/esm/icons",
);

/** Every name that Lucide knows, such as `key-round`. */
export const signNames = async () =>
	(await readdir(icons))
		.filter((file) => file.endsWith(".mjs"))
		.map((file) => file.slice(0, -4));

export async function lucide(name) {
	const read = async (file) => {
		const { __iconData } = await import(pathToFileURL(file).href);
		if (__iconData) return __iconData.node;
		// A sign that got a new name only points to it.
		const [, renamed] = /from '(.+)'/.exec(await readFile(file, "utf8"));
		return read(path.join(icons, renamed));
	};
	return read(path.join(icons, `${name.replaceAll("_", "-")}.mjs`));
}

/** The name of the app and its b, from the component that draws them on the Web. */
function logo(source) {
	const word = source.slice(0, source.indexOf("LOGO_SIGN"));
	const paths = [...word.matchAll(/<path d="([^"]+)"/g)].map(([, d]) => d);
	const sign = /path: "([^"]+)"/.exec(source)[1];
	// As high in the visible part of the symbol as in the drawn one: 0.685 of 72 dp.
	const scale = (0.685 * 72) / 102;
	const group = `\t<group android:scaleX="${scale}" android:scaleY="${scale}" android:translateX="${54 - (79 * scale) / 2}" android:translateY="${54 - (102 * scale) / 2}">\n${filled(sign, "#fff")}\n\t</group>`;
	return {
		"wordmark.xml": vector(423, 129.5, paths.map((d) => filled(d)).join("\n")),
		"logo_sign.xml": vector(79, 102, filled(sign)),
		"launcher_sign.xml": vector(108, 108, group),
	};
}

/* Fonts */

export async function fonts() {
	const decompress = uiRequire("wawoff2/decompress");
	const read = async (file) =>
		Buffer.from(
			await decompress(await readFile(path.join(ui, "src/fonts", file))),
		);
	return {
		"inter.ttf": await read("InterVariable.woff2"),
		"geist_mono.ttf": await read("GeistMono-Latin.woff2"),
	};
}

export async function write(folder, files) {
	await Promise.all(
		Object.entries(files).map(async ([name, content]) => {
			const file = path.join(folder, name);
			await mkdir(path.dirname(file), { recursive: true });
			await writeFile(file, content);
		}),
	);
}

async function main([res, kotlin, sources]) {
	if (!sources) throw new Error("Which folders?");
	await Promise.all(
		[res, kotlin].map((folder) => rm(folder, { recursive: true, force: true })),
	);
	const messages = async (language) =>
		JSON.parse(
			await readFile(
				path.join(root, `packages/i18n/messages/${language}.json`),
				"utf8",
			),
		);
	const [english, german] = await Promise.all([messages("en"), messages("de")]);
	const signs = Object.fromEntries(
		await Promise.all(
			(await usedSigns(sources)).map(async (name) => [
				`lucide_${name}.xml`,
				signXml(await lucide(name)),
			]),
		),
	);
	const wordmark = path.join(ui, "src/components/wordmark.tsx");
	await Promise.all([
		write(path.join(res, "values"), {
			"strings.xml": stringsXml(english, english),
		}),
		write(path.join(res, "values-de"), {
			"strings.xml": stringsXml(german, english),
		}),
		write(path.join(res, "drawable"), {
			...signs,
			...logo(await readFile(wordmark, "utf8")),
		}),
		write(path.join(res, "font"), await fonts()),
		write(path.join(kotlin, "com/bittery/mobile/ui/theme"), {
			"Tokens.kt": tokensKt(
				await readFile(path.join(ui, "src/tokens.css"), "utf8"),
			),
		}),
	]);
}

if (process.argv[1] === fileURLToPath(import.meta.url))
	await main(process.argv.slice(2));

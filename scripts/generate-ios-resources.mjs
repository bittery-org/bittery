/**
 * Writes what the iOS app shares with the Web: texts, design tokens, signs, fonts and the symbol of the
 * app. `apps/ios/prepare.sh` calls it, and nothing of it is in Git.
 *
 *     node scripts/generate-ios-resources.mjs <folder for the result> <Swift sources>...
 */
import { readdir, readFile, rm } from "node:fs/promises";
import path from "node:path";
import { fileURLToPath } from "node:url";
import {
	camel,
	fonts,
	look,
	lucide,
	pixels,
	placeholders,
	readTokens,
	root,
	shapePath,
	signNames,
	ui,
	write,
} from "./generate-mobile-resources.mjs";

/* Texts */

/** The order of the English text counts for every language. Xcode makes the names into labels. */
export function appleText(text, order) {
	if (order.length === 0) return text;
	return text
		.replaceAll("%", "%%")
		.replace(
			/\{(\w+)\}/g,
			(_, name) =>
				`%${order.indexOf(name) + 1}$(${camel(name.replaceAll("_", "-"))})@`,
		);
}

export function stringCatalog(languages) {
	const strings = {};
	for (const [key, original] of Object.entries(languages.en)) {
		// Names of the browser extension, which Chrome reads itself.
		if (key.startsWith("MSG_")) continue;
		const order = placeholders(original);
		strings[key] = {
			extractionState: "manual",
			localizations: Object.fromEntries(
				Object.entries(languages).map(([language, messages]) => [
					language,
					{
						stringUnit: {
							state: "translated",
							value: appleText(messages[key], order),
						},
					},
				]),
			),
		};
	}
	return json({ sourceLanguage: "en", strings, version: "1.1" });
}

const info = { author: "xcode", version: 1 };
const json = (value) => `${JSON.stringify(value, null, 2)}\n`;

/* Tokens */

const number = (value) => `${Number(value)}`;
const points = (value) => number(pixels(value));

/** How Swift writes what the look is made of. */
const swiftPen = {
	number,
	length: points,
	clear: ".clear",
	mix: (one, other, part) => `${one}.mix(with: ${other}, by: ${number(part)})`,
	noLayers: "[]",
	layer: (isInner, [x, y, blur, spread], tint) =>
		`Layer(isInner: ${isInner}, x: ${x}, y: ${y}, blur: ${blur}, spread: ${spread}, color: ${tint})`,
	layers: (layers) => `[\n\t\t\t${layers.join(",\n\t\t\t")},\n\t\t]`,
	ground: (top, bottom, height) =>
		`Ground(top: ${top}, bottom: ${bottom}, height: ${height ?? "nil"})`,
	type: { color: "Color", layers: "[Layer]", ground: "Ground" },
};

export function tokensSwift(source) {
	const { sizes, light, dark } = readTokens(source);
	const sized = (prefix, write) =>
		Object.entries(sizes)
			.filter(([name]) => name.startsWith(prefix))
			.map(
				([name, value]) =>
					`\tstatic let ${camel(name.replace(/^(font|transition)-/, ""))}: CGFloat = ${write(value)}`,
			)
			.join("\n");
	const seconds = (value) => number(Number.parseInt(value, 10) / 1000);
	const instance = (name, values) =>
		`\tstatic let ${name} = Look(\n\t\tisDark: ${name === "dark"},\n${look(
			values,
			swiftPen,
		)
			.map((entry) => `\t\t${entry.name}: ${entry.value}`)
			.join(",\n")}\n\t)`;
	const curve = /cubic-bezier\(([^)]+)\)/.exec(sizes["ease-move"])[1];
	const tags = Object.keys(light).filter((name) =>
		name.startsWith("color-tag-"),
	);
	return `// Generated from packages/ui/src/tokens.css. Do not edit.
import SwiftUI

/// What a phone has, also where the Web has other values for a wide window.
enum Sizes {
${sized("text-", points)}
${sized("tracking-", (value) => number(Number.parseFloat(value)))}
${sized("font-weight-", number)}
${sized("spacing-", points)}
	static let radiusBox: CGFloat = ${points(sizes["radius-box"])}
	static let radiusIn: CGFloat = ${points(sizes["radius-in"])}
	static let radiusMark: CGFloat = ${number(Number.parseInt(sizes["radius-mark"], 10) / 100)}
	static let durationFast = ${seconds(sizes["transition-duration-fast"])}
	static let durationSlow = ${seconds(sizes["transition-duration-slow"])}
	static func easeMove(_ duration: Double) -> Animation { .timingCurve(${curve}, duration: duration) }
}

struct Look: Sendable {
	let isDark: Bool
${look(light, swiftPen)
	.map(({ name, type }) => `\tlet ${name}: ${type}`)
	.join("\n")}

	var tags: [Color] { [${tags.map((name) => camel(name.slice(6))).join(", ")}] }

${instance("light", light)}

${instance("dark", dark)}
}
`;
}

/** The ground of the page as sRGB, for the picture that iOS shows before the app has started. */
export function launchColor(source) {
	const { light, dark } = readTokens(source);
	const srgb = ({ "color-page": page }) => {
		const [l, c, h] = /^oklch\((.+)\)$/.exec(page)[1].split(" ").map(Number);
		const [a, b] = [Math.cos, Math.sin].map(
			(of) => c * of((h * Math.PI) / 180),
		);
		const [long, middle, short] = [
			[0.3963377774, 0.2158037573],
			[-0.1055613458, -0.0638541728],
			[-0.0894841775, -1.291485548],
		].map(([x, y]) => (l + x * a + y * b) ** 3);
		const [red, green, blue] = [
			[4.0767416621, -3.3077115913, 0.2309699292],
			[-1.2684380046, 2.6097574011, -0.3413193965],
			[-0.0041960863, -0.7034186147, 1.707614701],
		].map(([x, y, z]) => {
			const linear = x * long + y * middle + z * short;
			const value =
				linear <= 0.0031308
					? 12.92 * linear
					: 1.055 * linear ** (1 / 2.4) - 0.055;
			return Math.min(1, Math.max(0, value)).toFixed(4);
		});
		return {
			"color-space": "srgb",
			components: { alpha: "1.000", blue, green, red },
		};
	};
	return json({
		colors: [
			{ color: srgb(light), idiom: "universal" },
			{
				appearances: [{ appearance: "luminosity", value: "dark" }],
				color: srgb(dark),
				idiom: "universal",
			},
		],
		info,
	});
}

/* Signs */

const svg = (width, height, body) =>
	`<svg xmlns="http://www.w3.org/2000/svg" width="${width}" height="${height}" viewBox="0 0 ${width} ${height}">${body}</svg>\n`;

export function signSvg(nodes) {
	const shapes = nodes.map(([tag, attributes]) => {
		const fill = attributes.fill === "currentColor" ? "#000" : "none";
		return `<path fill="${fill}" d="${shapePath(tag, attributes)}"/>`;
	});
	return svg(
		24,
		24,
		`<g stroke="#000" stroke-width="1.75" stroke-linecap="round" stroke-linejoin="round">${shapes.join("")}</g>`,
	);
}

/** The signs that the Swift sources name, as `.lucideKeyRound`. */
async function usedSigns(sources) {
	const read = async (folder) =>
		(await readdir(folder, { recursive: true }))
			.filter((file) => file.endsWith(".swift"))
			.map((file) => readFile(path.join(folder, file), "utf8"));
	const texts = await Promise.all(
		(await Promise.all(sources.map(read))).flat(),
	);
	const known = new Map(
		(await signNames()).map((name) => [camel(`lucide-${name}`), name]),
	);
	const used = new Set(
		[...texts.join("\n").matchAll(/\.(lucide[A-Z]\w*)/g)].map(
			([, symbol]) => symbol,
		),
	);
	return [...used].sort().map((symbol) => {
		if (!known.has(symbol)) throw new Error(`Lucide has no ${symbol}`);
		return known.get(symbol);
	});
}

const imageSet = (name, picture, rendering = "template") => ({
	[`Shared.xcassets/${name}.imageset/${name}.svg`]: picture,
	[`Shared.xcassets/${name}.imageset/Contents.json`]: json({
		images: [{ filename: `${name}.svg`, idiom: "universal" }],
		info,
		properties: {
			"preserves-vector-representation": true,
			"template-rendering-intent": rendering,
		},
	}),
});

/** The name of the app and its b, from the component that draws them on the Web. */
export function logo(source) {
	const word = source.slice(0, source.indexOf("LOGO_SIGN"));
	const paths = [...word.matchAll(/<path d="([^"]+)"/g)].map(([, d]) => d);
	const sign = /path: "([^"]+)"/.exec(source)[1];
	const filled = (d, fill = "#000") => `<path fill="${fill}" d="${d}"/>`;
	// As high in the symbol as in the drawn one: 0.685 of its side.
	const scale = (0.685 * 1024) / 102;
	const middle = `translate(${512 - (79 * scale) / 2} ${512 - (102 * scale) / 2}) scale(${scale})`;
	return {
		...imageSet(
			"wordmark",
			svg(423, 129.5, paths.map((d) => filled(d)).join("")),
		),
		...imageSet("logo_sign", svg(79, 102, filled(sign))),
		"AppIcon.icon/Assets/sign.svg": svg(
			1024,
			1024,
			`<g transform="${middle}">${filled(sign, "#fff")}</g>`,
		),
		"AppIcon.icon/icon.json": json({
			// The violet of the launcher on Android.
			fill: { solid: "srgb:0.35294,0.24706,0.81569,1.00000" },
			groups: [
				{
					layers: [
						{
							glass: false,
							"image-name": "sign.svg",
							name: "sign",
							// On the black ground of a dark home screen the violet of the ground is too weak.
							"fill-specializations": [
								{
									appearance: "dark",
									value: { solid: "srgb:0.70980,0.64706,1.00000,1.00000" },
								},
							],
						},
					],
					shadow: { kind: "none", opacity: 0 },
					translucency: { enabled: false, value: 0 },
				},
			],
			"supported-platforms": { squares: ["iOS"] },
		}),
	};
}

/** The marks of card schemes, which keep their own colours. */
export const cardMarks = (source) =>
	Object.assign(
		{},
		...[...source.matchAll(/(\w+): svg\(\s*'([^']+)'/g)].map(([, name, body]) =>
			imageSet(`card_${name}`, svg(24, 24, body), "original"),
		),
	);

async function main([target, ...sources]) {
	if (sources.length === 0) throw new Error("Which folders?");
	const text = (file) => readFile(path.join(root, file), "utf8");
	const [en, de, css, wordmark, cards, signs, inter] = await Promise.all([
		text("packages/i18n/messages/en.json"),
		text("packages/i18n/messages/de.json"),
		text("packages/ui/src/tokens.css"),
		readFile(path.join(ui, "src/components/wordmark.tsx"), "utf8"),
		text("packages/app/src/items/card-mark.ts"),
		usedSigns(sources),
		fonts(),
	]);
	const pictures = await Promise.all(
		signs.map(async (name) =>
			imageSet(
				`lucide_${name.replaceAll("-", "_")}`,
				signSvg(await lucide(name)),
			),
		),
	);
	await rm(target, { recursive: true, force: true });
	await write(target, {
		"Localizable.xcstrings": stringCatalog({
			en: JSON.parse(en),
			de: JSON.parse(de),
		}),
		"Tokens.swift": tokensSwift(css),
		"Shared.xcassets/Contents.json": json({ info }),
		"Shared.xcassets/page.colorset/Contents.json": launchColor(css),
		...Object.assign({}, ...pictures),
		...logo(wordmark),
		...cardMarks(cards),
		...inter,
	});
}

if (process.argv[1] === fileURLToPath(import.meta.url))
	await main(process.argv.slice(2));

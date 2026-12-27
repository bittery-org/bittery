import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import de from "../packages/i18n/messages/de.json" with { type: "json" };
import en from "../packages/i18n/messages/en.json" with { type: "json" };
import {
	appleText,
	logo,
	signSvg,
	stringCatalog,
	tokensSwift,
} from "./generate-ios-resources.mjs";

const ui = new URL("../packages/ui/src/", import.meta.url);

test("iOS AutoFill keeps the texts it shares with the browser popup", async () => {
	const view = await readFile(
		new URL("../apps/ios/BitteryAutoFill/AutoFillView.swift", import.meta.url),
		"utf8",
	);
	const { strings } = JSON.parse(stringCatalog({ en, de }));
	for (const [, symbol] of view.matchAll(/\.(window[A-Z]\w*)/g)) {
		const key = symbol.replace(
			/[A-Z]/g,
			(letter) => `_${letter.toLowerCase()}`,
		);
		for (const locale of ["en", "de"]) {
			assert.ok(
				strings[key]?.localizations[locale].stringUnit.value,
				`${key} (${locale})`,
			);
		}
	}
});

test("values keep their names and the order of the English text", () => {
	const catalog = JSON.parse(
		stringCatalog({
			en: { left: "{count} of {total_size}, 100 %" },
			de: { left: "Von {total_size} sind {count} da, 100 %" },
		}),
	);
	const { en, de } = catalog.strings.left.localizations;
	assert.equal(en.stringUnit.value, "%1$(count)@ of %2$(totalSize)@, 100 %%");
	assert.equal(
		de.stringUnit.value,
		"Von %2$(totalSize)@ sind %1$(count)@ da, 100 %%",
	);
	assert.equal(appleText("100 %", []), "100 %");
});

test("every value of the look has a place in Swift", async () => {
	const swift = tokensSwift(await readFile(new URL("tokens.css", ui), "utf8"));
	assert.match(swift, /spacingRow: CGFloat = 58\n/);
	assert.match(
		swift,
		/dark = Look\(\n\t\tisDark: true,\n\t\tpage: oklch\(0\.142, 0\.006, 285\)/,
	);
	assert.match(swift, /lift: Ground\(top: .+, height: 144\)/);
	assert.match(
		swift,
		/Layer\(isInner: true, x: 0, y: 1, blur: 0, spread: 0, color: oklch\(1, 0, 0, 0\.09\)\)/,
	);
	assert.doesNotMatch(swift, /undefined|NaN|var\(--/);
});

test("signs and the logo become pictures", async () => {
	assert.match(
		signSvg([["line", { x1: "1", y1: "2", x2: "3", y2: "4" }]]),
		/stroke-width="1.75".+<path fill="none" d="M1 2L3 4"\/>/,
	);
	const files = logo(
		await readFile(new URL("components/wordmark.tsx", ui), "utf8"),
	);
	assert.match(
		files["Shared.xcassets/wordmark.imageset/wordmark.svg"],
		/viewBox="0 0 423 129.5"/,
	);
	assert.ok(files["AppIcon.icon/icon.json"]);
});

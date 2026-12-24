import assert from "node:assert/strict";
import { readFile } from "node:fs/promises";
import test from "node:test";
import {
	androidText,
	readTokens,
	shapePath,
	stringsXml,
	tokensKt,
} from "./generate-mobile-resources.mjs";

const css = await readFile(
	new URL("../packages/ui/src/tokens.css", import.meta.url),
	"utf8",
);

test("a text keeps every character that Android reads as a command", () => {
	assert.equal(
		androidText(`Let's "go" & <see>\nnow`, []),
		`Let\\'s \\"go\\" &amp; &lt;see>\\nnow`,
	);
	assert.equal(androidText("@home", []), "\\@home");
	assert.equal(androidText(" at the edge", []), '" at the edge"');
	assert.equal(androidText("!@#$%^&*", []), "!@#$%^&amp;*");
});

test("values keep the order of the English text in every language", () => {
	const english = { left: "{count} of {total}, 100 %" };
	const german = { left: "Von {total} sind {count} da, 100 %" };
	assert.match(stringsXml(english, english), />%1\$s of %2\$s, 100 %%</);
	assert.match(
		stringsXml(german, english),
		/>Von %2\$s sind %1\$s da, 100 %%</,
	);
});

test("the dark look starts from the light one, and the phone has its own sizes", () => {
	const { sizes, light, dark } = readTokens(css);
	assert.equal(sizes["spacing-row"], "3.625rem");
	assert.equal(sizes["spacing-inset"], "0.75rem");
	assert.notEqual(light["color-page"], dark["color-page"]);
	assert.equal(light["color-key-hover"], dark["color-key-hover"]);
});

test("every value of the look has a place in Kotlin", () => {
	const kotlin = tokensKt(css);
	assert.match(
		kotlin,
		/DarkLook = Look\(\n\tisDark = true,\n\tpage = oklch\(0\.142f, 0\.006f, 285f\)/,
	);
	assert.match(kotlin, /vaultTeal = oklch\(0\.755f, 0\.098f, 205f\)/);
	assert.match(kotlin, /lift = Ground\(.+, 144\.dp\)/);
	assert.match(
		kotlin,
		/Layer\(true, 0\.dp, 1\.dp, 0\.dp, 0\.dp, oklch\(1f, 0f, 0f, 0\.09f\)\)/,
	);
	assert.doesNotMatch(kotlin, /undefined|NaN|var\(/);
});

test("shapes become paths", () => {
	assert.equal(
		shapePath("line", { x1: "1", y1: "2", x2: "3", y2: "4" }),
		"M1 2L3 4",
	);
	assert.equal(
		shapePath("rect", { x: "2", y: "4", width: "20", height: "16", rx: "2" }),
		"M4 4h16a2 2 0 0 1 2 2v12a2 2 0 0 1 -2 2h-16a2 2 0 0 1 -2 -2v-12a2 2 0 0 1 2 -2z",
	);
	assert.throws(() => shapePath("text", {}), /unknown shape/);
});

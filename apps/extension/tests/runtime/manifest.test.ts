import { expect, test } from "bun:test";
import { createHash } from "node:crypto";
import { readFileSync } from "node:fs";
import manifest from "../../manifest.config.js";

/** Whoever opens one of these is taken for a person who uses Bittery itself, or for the Runtime. */
const TRUSTED_PAGES = ["popup.html"];

test("no website can open a trusted page of the Extension", () => {
	const { web_accessible_resources: opened = [] } = manifest as {
		web_accessible_resources?: { resources: string[] }[];
	};
	const matches = (pattern: string, page: string) =>
		new RegExp(
			`^${pattern
				.replace(/^\//, "")
				.split("*")
				.map((part) => part.replace(/[.+?^${}()|[\]\\]/g, "\\$&"))
				.join(".*")}$`,
		).test(page);
	expect(matches("*.html", "popup.html")).toBe(true);
	for (const { resources } of opened)
		for (const pattern of resources)
			for (const page of TRUSTED_PAGES)
				expect({ pattern, opens: matches(pattern, page) }).toEqual({
					pattern,
					opens: false,
				});
});

test("the desktop app knows the id that Chrome makes of the key", () => {
	const key = Buffer.from((manifest as { key: string }).key, "base64");
	const digest = createHash("sha256").update(key).digest("hex").slice(0, 32);
	const id = [...digest]
		.map((digit) => String.fromCharCode(97 + Number.parseInt(digit, 16)))
		.join("");
	const known = new URL(
		"../../../desktop/src-tauri/src/browsers/extension.rs",
		import.meta.url,
	);
	expect(readFileSync(known, "utf8")).toContain(`"${id}"`);
});

test("the companion has no browser Runtime or network permission for a Server client", () => {
	const spec = manifest as {
		permissions: string[];
		content_security_policy: { extension_pages: string };
	};
	expect(spec.content_security_policy.extension_pages).toContain(
		"connect-src 'none'",
	);
	expect(spec.permissions).toContain("offscreen");
	expect(spec.permissions).toContain("favicon");
	expect(spec.permissions).not.toContain("unlimitedStorage");
	expect(spec.content_security_policy.extension_pages).not.toContain(
		"wasm-unsafe-eval",
	);
});

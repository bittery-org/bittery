import { readFileSync } from "node:fs";
import { defineManifest } from "@crxjs/vite-plugin";

// Derived rather than tracked in scripts/sync-version.mjs so the version users
// see in the browser cannot drift from the rest of the release.
const { version } = JSON.parse(
	readFileSync(new URL("./package.json", import.meta.url), "utf8"),
);

export default defineManifest({
	manifest_version: 3,
	default_locale: "en",
	name: "__MSG_extName__",
	version,
	description: "__MSG_extDescription__",
	// 127 is the first one that opens the window by itself, for a passkey.
	minimum_chrome_version: "127",
	permissions: ["clipboardWrite", "offscreen", "unlimitedStorage"],
	host_permissions: ["<all_urls>"],
	action: {
		default_popup: "popup.html",
		default_icon: {
			16: "icons/icon-16.png",
			32: "icons/icon-32.png",
			48: "icons/icon-48.png",
			128: "icons/icon-128.png",
		},
	},
	background: {
		service_worker: "src/runtime/service-worker.ts",
		type: "module",
	},
	content_scripts: [
		{
			matches: ["<all_urls>"],
			js: ["src/runtime/passkey-page.iife.ts"],
			run_at: "document_start",
			world: "MAIN",
		},
		{
			matches: ["<all_urls>"],
			js: ["src/runtime/passkey-content.iife.ts"],
			run_at: "document_start",
		},
		{
			matches: ["<all_urls>"],
			js: ["src/runtime/fill-content.iife.ts"],
			run_at: "document_idle",
		},
	],
	icons: {
		16: "icons/icon-16.png",
		32: "icons/icon-32.png",
		48: "icons/icon-48.png",
		128: "icons/icon-128.png",
	},
	content_security_policy: {
		extension_pages:
			"script-src 'self' 'wasm-unsafe-eval'; object-src 'none'; base-uri 'none'; form-action 'none'",
	},
	web_accessible_resources: [
		{
			resources: ["list.html", "assets/*"],
			matches: ["<all_urls>"],
			// So that no website can look whether Bittery is there. Chrome 127 does not do it yet.
			use_dynamic_url: true,
		},
	],
});

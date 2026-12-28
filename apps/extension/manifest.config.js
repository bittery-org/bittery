import { readFileSync } from "node:fs";
import { defineManifest } from "@crxjs/vite-plugin";

// Derived rather than tracked in scripts/sync-version.mjs so the version users
// see in the browser cannot drift from the rest of the release.
const { version } = JSON.parse(
	readFileSync(new URL("./package.json", import.meta.url), "utf8"),
);

export default defineManifest({
	// Gives the Extension the same id on every computer, so that the desktop app knows it. The private
	// half was thrown away. A store has a key of its own and does not take this one.
	key: "MIIBIjANBgkqhkiG9w0BAQEFAAOCAQ8AMIIBCgKCAQEAjqFp9zztfRenuQzYbOnnZwZeEFi5NicBwWo+i3ifo/OTQNoLdY7PtmHIYQTX53sEGY0EdZRPa9U7TFfuUBTycL2WZXtCPsHAAxzRy15kdIlqM3xU5kjVSxBLCoRb00GLBGH5HDlUFHqqrCBHFSAwcsF+vn90EqLNH0nPq2JIQntgLPSNJzRRCz0hNlc9MWnCXp1W5joCrFIz+4uR4e/I7r7gxKc9Azb9v00jNhJkL0cZFtcX+JL4fRm5MshTJF2uqVUDx/562D9kFCzpnOsZZAFHTgYyjDMTITSvCbDyuTltqIrww0WQRQHkvP3CifUblyj6y1S4ggGedjrA3xrR2QIDAQAB",
	manifest_version: 3,
	default_locale: "en",
	name: "__MSG_extName__",
	version,
	description: "__MSG_extDescription__",
	// 127 is the first one that opens the window by itself, for a passkey.
	minimum_chrome_version: "127",
	permissions: [
		"clipboardWrite",
		"contextMenus",
		// Read a site's saved picture in the popup, without contacting any Server.
		"favicon",
		"nativeMessaging",
		"offscreen",
		"storage",
		"webNavigation",
		// For servers that ask for a login before they show a page.
		"webRequest",
		"webRequestAuthProvider",
	],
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
	commands: {
		// Somebody can choose other keys in the browser.
		"fill-in": {
			suggested_key: { default: "Ctrl+Shift+L", mac: "Command+Shift+L" },
			description: "__MSG_menuLogin__",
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
			"script-src 'self'; connect-src 'none'; object-src 'none'; base-uri 'none'; form-action 'none'",
	},
	web_accessible_resources: [
		{
			resources: ["list.html", "assets/*"],
			matches: ["<all_urls>"],
			// So that no website finds Bittery by asking for these files. Chrome 127 does not do it yet. A website can
			// still notice it by what it does in the page, such as taking part in passkeys.
			use_dynamic_url: true,
		},
	],
});

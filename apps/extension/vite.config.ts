import { crx } from "@crxjs/vite-plugin";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";
import manifest from "./manifest.config.js";

/** The pages that the content script shows inside a website. */
const framePages = (manifest.web_accessible_resources ?? [])
	.flatMap(({ resources }) => resources)
	.filter((file) => file.endsWith(".html"));

export default defineConfig(({ command }) => ({
	plugins: [
		react({
			// Exclude service worker from React Refresh (no window/DOM APIs available)
			exclude: [/src\/background\//],
		}),
		tailwindcss(),
		crx({ manifest }),
	],
	resolve: {
		alias: {
			"@": "/src",
		},
	},
	optimizeDeps: {
		include: [
			"@bittery/i18n/paraglide/messages",
			"@bittery/i18n/paraglide/runtime",
		],
	},
	server: {
		cors: {
			origin: [/chrome-extension:\/\//],
		},
	},
	// CRX builds only the pages that the manifest opens itself, like the popup, and copies these.
	// In development it serves them all, and as inputs their scripts would be registered twice.
	build: command === "build" ? { rolldownOptions: { input: framePages } } : {},
}));

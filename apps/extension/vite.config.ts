import path from "node:path";
import { fileURLToPath } from "node:url";
import { crx } from "@crxjs/vite-plugin";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";
import manifest from "./manifest.config.js";

const root = path.dirname(fileURLToPath(import.meta.url));
/** The manifest opens only the small window itself. */
const pages = ["offscreen.html", "list.html"];

export default defineConfig(({ command }) => ({
	plugins: [react(), tailwindcss(), crx({ manifest })],
	resolve: { alias: { "@": path.join(root, "src") } },
	server: { cors: { origin: [/chrome-extension:\/\//] } },
	// In development the server has all pages, and as inputs their scripts would be registered twice.
	build:
		command === "build"
			? {
					rolldownOptions: {
						input: pages.map((page) => path.join(root, page)),
					},
				}
			: {},
}));

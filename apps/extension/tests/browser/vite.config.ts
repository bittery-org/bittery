/**
 * Builds the Extension on the Runtime for the browser tests: the released pages and the new host, without
 * the old background and its content scripts. It is never released. Ticket 76 replaces it with the
 * ordinary build.
 */

import path from "node:path";
import { fileURLToPath } from "node:url";
import { crx, type ManifestV3Export } from "@crxjs/vite-plugin";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";
import manifest from "../../manifest.config.js";

const root = path.resolve(
	path.dirname(fileURLToPath(import.meta.url)),
	"../..",
);

export const BUILT_EXTENSION = path.join(
	root,
	"node_modules/.cache/runtime-extension",
);

export default defineConfig({
	root,
	plugins: [
		react(),
		tailwindcss(),
		{
			name: "window-for-tests",
			transformIndexHtml: {
				order: "pre",
				handler: (html) =>
					html.replace("/src/popup.tsx", "/tests/browser/window.ts"),
			},
		},
		crx({
			manifest: {
				...manifest,
				minimum_chrome_version: "127",
				permissions: ["offscreen", "clipboardWrite"],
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
					{
						matches: ["http://localhost/*"],
						js: ["tests/browser/content.ts"],
						all_frames: true,
					},
				],
				web_accessible_resources: [
					{
						resources: ["list.html", "assets/*"],
						matches: ["<all_urls>"],
						use_dynamic_url: true,
					},
				],
			} as ManifestV3Export,
		}),
	],
	resolve: { alias: { "@": path.join(root, "src") } },
	build: {
		outDir: BUILT_EXTENSION,
		emptyOutDir: true,
		rolldownOptions: {
			input: [path.join(root, "offscreen.html"), path.join(root, "list.html")],
		},
	},
});

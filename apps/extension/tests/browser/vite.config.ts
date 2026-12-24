/**
 * Builds the Extension as it is released, with two things for the browser tests: a window whose client
 * they can reach, and a script that does on a website what a hostile one could do.
 */

import path from "node:path";
import { fileURLToPath } from "node:url";
import { crx, type ManifestV3Export } from "@crxjs/vite-plugin";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";
import released from "../../manifest.config.js";

const root = path.resolve(
	path.dirname(fileURLToPath(import.meta.url)),
	"../..",
);
const manifest = released as { content_scripts: object[] };

export const BUILT_EXTENSION = path.join(
	root,
	"node_modules/.cache/tested-extension",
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
					html.replace("/src/window/popup.ts", "/tests/browser/window.ts"),
			},
		},
		crx({
			manifest: {
				...manifest,
				content_scripts: [
					...manifest.content_scripts,
					{
						matches: ["http://localhost/*", "http://stranger.localhost/*"],
						js: ["tests/browser/content.ts"],
						all_frames: true,
					},
				],
			} as unknown as ManifestV3Export,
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

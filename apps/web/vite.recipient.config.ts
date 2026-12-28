import { existsSync } from "node:fs";
import tailwindcss from "@tailwindcss/vite";
import viteReact from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// Only these resources are installed beside the share listener. No SPA, public folder,
// devtools, route discovery, worker or application bootstrap.
export default defineConfig({
	plugins: [
		tailwindcss(),
		viteReact(),
		{
			name: "require-recipient-wasm",
			buildStart() {
				if (
					!existsSync(
						new URL(
							"../../packages/crypto/wasm/generated/wasm-bindgen/index_bg.wasm",
							import.meta.url,
						),
					)
				)
					this.error(
						"Run pnpm build:crypto-wasm before building the share page",
					);
			},
		},
	],
	resolve: { tsconfigPaths: true },
	base: "/recipient/",
	publicDir: false,
	build: {
		outDir: "dist/recipient",
		rolldownOptions: {
			input: "src/recipient.tsx",
			output: {
				codeSplitting: false,
				entryFileNames: "recipient.js",
				assetFileNames: "[name][extname]",
			},
		},
	},
});

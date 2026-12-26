import { readFileSync } from "node:fs";
import tailwindcss from "@tailwindcss/vite";
import { tanstackRouter } from "@tanstack/router-plugin/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// What stands in the settings. A release has the same version everywhere, see `RELEASING.md`.
process.env.VITE_APP_VERSION ??= JSON.parse(
	readFileSync(new URL("./package.json", import.meta.url), "utf8"),
).version;

export default defineConfig({
	plugins: [
		tanstackRouter({
			target: "react",
			autoCodeSplitting: true,
		}),
		react(),
		tailwindcss(),
	],
	resolve: {
		tsconfigPaths: true,
	},
	clearScreen: false,
	server: {
		port: 3002,
		strictPort: true,
		watch: {
			ignored: ["**/src-tauri/**"],
		},
	},
});

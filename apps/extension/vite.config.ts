import path from "node:path";
import { fileURLToPath } from "node:url";
import { crx } from "@crxjs/vite-plugin";
import tailwindcss from "@tailwindcss/vite";
import react from "@vitejs/plugin-react";
import { defineConfig } from "vite";
import manifest from "./manifest.config.js";

const root = path.dirname(fileURLToPath(import.meta.url));
export default defineConfig(() => ({
	plugins: [react(), tailwindcss(), crx({ manifest })],
	resolve: { alias: { "@": path.join(root, "src") } },
	server: { cors: { origin: [/chrome-extension:\/\//] } },
}));

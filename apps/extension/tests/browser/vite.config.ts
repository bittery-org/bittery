import path from "node:path";
import { fileURLToPath } from "node:url";
import { defineConfig, mergeConfig } from "vite";
import release from "../../vite.config";

const root = fileURLToPath(new URL("../../", import.meta.url));
export const BUILT_EXTENSION = path.join(
	root,
	"node_modules/.cache/tested-extension",
);

export default defineConfig(
	mergeConfig(release({ command: "build", mode: "production" }), {
		root,
		build: { outDir: BUILT_EXTENSION, emptyOutDir: true },
	}),
);

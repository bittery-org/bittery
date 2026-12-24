import { readFileSync } from "node:fs";
import tailwindcss from "@tailwindcss/vite";
import { tanstackStart } from "@tanstack/react-start/plugin/vite";
import viteReact from "@vitejs/plugin-react";
import { defineConfig } from "vite";

// What stands in the settings and what the Server hears from this client. A release has the same version
// everywhere, see `RELEASING.md`.
process.env.VITE_APP_VERSION ??= JSON.parse(
	readFileSync(new URL("../../package.json", import.meta.url), "utf8"),
).version;

// Deliberately unprefixed: this configures the dev server itself, not client
// code, so it must not reach `import.meta.env`. Set by playwright.config.ts.
const isE2E = process.env.E2E === "1";

/**
 * Where the Server of this dev server runs. The browser sees one address for both, as behind the Caddy of
 * an installation, because the cookie that opens a Server goes to no other one.
 */
const SERVER = process.env.BITTERY_DEV_SERVER ?? "http://localhost:3000";
const proxy = Object.fromEntries(
	// "/favicon.ico" belongs to the page itself.
	["/api/", "/cdn/", "/favicon/"].map((path) => [path, SERVER]),
);

export default defineConfig({
	plugins: [
		tailwindcss(),
		tanstackStart({
			spa: {
				enabled: true,
				prerender: {
					outputPath: "/index.html",
					crawlLinks: true,
					retryCount: 3,
				},
			},
		}),
		viteReact(),
	],
	resolve: {
		// `worker` inherits this, so the worker bundle resolves `@/*` too.
		tsconfigPaths: true,
	},
	worker: {
		format: "es",
	},
	server: {
		host: true,
		port: 3001,
		allowedHosts: ["bittery.test"],
		proxy,
		// One dev server serves every Playwright worker, and a dependency
		// re-optimization broadcasts `full-reload` to all of them at once - so one
		// worker's navigation reloads the others' pages mid-flow.
		...(isE2E && { hmr: false }),
	},
	// Paraglide emits one module per message (thousands). Unbundled, an HTTP/2
	// proxy such as Caddy fans them out into more concurrent upstream
	// connections than the dev server accepts, and the page load fails with 502s.
	// The runtime goes with them: bundled apart, the messages keep a second copy of
	// the current locale, and choosing German changes nothing.
	optimizeDeps: {
		include: [
			"@bittery/i18n/paraglide/messages",
			"@bittery/i18n/paraglide/runtime",
		],
	},
	// Discovered lazily (recovery-kit imports pdf-lib on demand, and the router
	// code-splits every route), which is what triggers that mid-run re-optimize.
	...(isE2E && {
		optimizeDeps: {
			noDiscovery: true,
			include: [
				"react",
				"react-dom",
				"react/jsx-dev-runtime",
				"react/jsx-runtime",
				"react-dom/client",
				"@tanstack/react-router > @tanstack/react-store",
				"@dnd-kit/core",
				"@tanstack/react-form",
				"@tanstack/react-query",
				"@tanstack/react-query-devtools",
				"date-fns",
				"date-fns/locale",
				"@bittery/app > jszip",
				"lucide-react",
				"nanoid",
				"next-themes",
				"@bittery/app > pdf-lib",
				"@bittery/app > qr",
				"@bittery/app > qr/decode.js",
				"@tanstack/react-router > @tanstack/react-store > use-sync-external-store/shim",
				"@tanstack/react-router > @tanstack/react-store > use-sync-external-store/shim/with-selector",
				"@bittery/shared > zxcvbn",
				"@bittery/ui > @base-ui/react > use-sync-external-store/shim",
				"@bittery/ui > @base-ui/react > use-sync-external-store/shim/with-selector",
			],
		},
	}),
});

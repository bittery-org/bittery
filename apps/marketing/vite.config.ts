import { tanstackStart } from "@tanstack/react-start/plugin/vite";
import viteReact from "@vitejs/plugin-react";
import { nitro } from "nitro/vite";
import { defineConfig, type Plugin } from "vite";

// Every page is finished HTML after the build. React only writes it and is not sent to the browser: what runs there is
// src/client.ts.
export default defineConfig({
	plugins: [
		emitStyles(),
		tanstackStart({
			prerender: { enabled: true, filter: ({ path }) => !path.includes("#") },
		}),
		nitro({
			compressPublicAssets: true,
			routeRules: {
				// Addresses of the website before this one.
				"/download": { redirect: { to: "/apps", status: 301 } },
				"/contact": { redirect: { to: "/imprint", status: 301 } },
				"/roadmap": { redirect: { to: "/", status: 301 } },
				"/about": { redirect: { to: "/", status: 301 } },
				"/docs/security": { redirect: { to: "/security", status: 301 } },
				"/docs/account": { redirect: { to: "/docs", status: 301 } },
				"/docs/getting-started": { redirect: { to: "/docs", status: 301 } },
				"/docs/self-hosting": { redirect: { to: "/docs", status: 301 } },
			},
		}),
		viteReact(),
	],
});

/** The browser gets the styles as links in the finished HTML. Its build must emit them although no script uses them. */
function emitStyles(): Plugin {
	return {
		name: "emit-styles",
		enforce: "post",
		transform: {
			filter: { id: /\/src\/styles\/\w+\.css\?url$/ },
			handler: (code) => ({
				code,
				moduleSideEffects: "no-treeshake",
				map: null,
			}),
		},
	};
}

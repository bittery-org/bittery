import { tanstackStart } from "@tanstack/react-start/plugin/vite";
import viteReact from "@vitejs/plugin-react";
import { nitro } from "nitro/vite";
import { defineConfig, type Plugin } from "vite";

const errorPages = ["/404.html", "/de/404.html"];

export default defineConfig({
	plugins: [
		emitStyles(),
		tanstackStart(),
		nitro({
			preset: "static",
			prerender: {
				routes: ["/", "/de", "/sitemap.xml", ...errorPages],
				crawlLinks: true,
				failOnError: true,
			},
			hooks: {
				// Save the router's own 404 pages. A broken link anywhere else still fails the build.
				"prerender:generate"(page) {
					if (page.error?.status === 404 && errorPages.includes(page.route)) {
						delete page.error;
					}
				},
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

import { createFileRoute } from "@tanstack/react-router";
import { guideSlugs } from "../site/guides";
import type { Lang } from "../site/language";
import { guidePath, PAGES, SITE } from "../site/links";

/** Every page with its address in the other language. */
const sitemap = () => {
	const pages: Record<Lang, string>[] = [
		...Object.values(PAGES),
		...guideSlugs().map((slug) => ({
			en: guidePath("en", slug),
			de: guidePath("de", slug),
		})),
	];
	const url = (path: string) => new URL(path, SITE).href;
	const entries = pages.flatMap((paths) => {
		const alternates = (["en", "de"] as const).map(
			(lang) =>
				`\t\t<xhtml:link rel="alternate" hreflang="${lang}" href="${url(paths[lang])}"/>`,
		);
		return [paths.en, paths.de].map(
			(path) =>
				`\t<url>\n\t\t<loc>${url(path)}</loc>\n${alternates.join("\n")}\n\t</url>`,
		);
	});
	return `<?xml version="1.0" encoding="UTF-8"?>\n<urlset xmlns="http://www.sitemaps.org/schemas/sitemap/0.9" xmlns:xhtml="http://www.w3.org/1999/xhtml">\n${entries.join("\n")}\n</urlset>\n`;
};

export const Route = createFileRoute("/sitemap.xml")({
	server: {
		handlers: {
			GET: () =>
				new Response(sitemap(), {
					headers: { "Content-Type": "application/xml" },
				}),
		},
	},
});

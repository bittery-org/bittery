import { type Lang, translator } from "./language";
import { SITE } from "./links";
import { ASSETS } from "./styles";

interface HeadOptions {
	lang: Lang;
	title: string;
	description: string;
	paths: Record<Lang, string>;
	/** The first page has films. Texts have no pictures of the app. */
	kind?: "home" | "page" | "text";
}

export const STYLES = {
	home: [ASSETS.excerpts, ASSETS.site, ASSETS.home],
	page: [ASSETS.excerpts, ASSETS.site, ASSETS.pages],
	text: [ASSETS.site, ASSETS.pages],
};

/** What stands in the head of a page, for browsers, search engines and previews of links. */
export const head = ({
	lang,
	title,
	description,
	paths,
	kind = "page",
}: HeadOptions) => {
	const url = (path: string) => new URL(path, SITE).href;
	const image = url(`/og-image-${lang}.png`);
	return {
		meta: [
			{ title },
			{ name: "description", content: description },
			{ property: "og:type", content: "website" },
			{ property: "og:site_name", content: "Bittery" },
			{ property: "og:title", content: title },
			{ property: "og:description", content: description },
			{ property: "og:url", content: url(paths[lang]) },
			{ property: "og:locale", content: translator(lang)("en_US", "de_DE") },
			{ property: "og:image", content: image },
			{ property: "og:image:width", content: "1200" },
			{ property: "og:image:height", content: "630" },
			{ name: "twitter:card", content: "summary_large_image" },
		],
		links: [
			{ rel: "canonical", href: url(paths[lang]) },
			{ rel: "alternate", hrefLang: "en", href: url(paths.en) },
			{ rel: "alternate", hrefLang: "de", href: url(paths.de) },
			{ rel: "alternate", hrefLang: "x-default", href: url(paths.en) },
			{
				rel: "preload",
				href: ASSETS.inter,
				as: "font",
				type: "font/woff2",
				crossOrigin: "anonymous" as const,
			},
			...STYLES[kind].map((href) => ({ rel: "stylesheet", href })),
		],
	};
};

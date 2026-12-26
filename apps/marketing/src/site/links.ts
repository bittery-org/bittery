import type { Lang } from "./language";

export const SITE = "https://bittery.com";
export const GITHUB = "https://github.com/bittery-org/bittery";

/** The pages that exist in both languages. Guides are added by path, see `guidePath`. */
export const PAGES = {
	home: { en: "/", de: "/de" },
	security: { en: "/security", de: "/de/sicherheit" },
	apps: { en: "/apps", de: "/de/apps" },
	docs: { en: "/docs", de: "/de/docs" },
	imprint: { en: "/imprint", de: "/de/impressum" },
	privacy: { en: "/privacy", de: "/de/datenschutz" },
} satisfies Record<string, Record<Lang, string>>;
export type PageName = keyof typeof PAGES;

export const guidePath = (lang: Lang, slug: string) =>
	`${PAGES.docs[lang]}/${slug}`;

/** Where the apps can be had. A store without an address gets no button. */
export const STORES: Record<"chrome" | "ios" | "android", string | null> = {
	chrome: null,
	ios: null,
	android: null,
};

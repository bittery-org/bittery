export type Lang = "en" | "de";
export const LANGUAGES: Record<Lang, string> = { de: "Deutsch", en: "English" };

/** Every text of the website stands in the code in both languages, side by side. */
export const translator =
	(lang: Lang) =>
	(en: string, de: string): string =>
		lang === "de" ? de : en;

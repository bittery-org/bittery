import { createContext, useContext } from "react";
import type { AppLocale, CompiledMessages } from "../index";

interface I18n {
	locale: AppLocale;
	/** Whoever only visits, like the reader of a share link, leaves nothing behind in the browser. */
	setLocale: (locale: AppLocale, options?: { isStored?: boolean }) => void;
	m: CompiledMessages;
}

/** Filled by the `I18nProvider` of `./browser`. */
export const I18nContext = createContext<I18n | null>(null);

export function useI18n(): I18n {
	const i18n = useContext(I18nContext);
	if (!i18n) throw new Error("useI18n must be used within an I18nProvider");
	return i18n;
}

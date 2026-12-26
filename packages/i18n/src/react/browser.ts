/**
 * The language of a page: it leads Paraglide's locale, which belongs to a module, to React.
 *
 * Every `window` and `document` is guarded, because Web also renders its pages without a browser. And
 * Paraglide can throw as long as it has no locale.
 */

import { m } from "@bittery/i18n/paraglide/messages";
import {
	getLocale,
	overwriteGetLocale,
	overwriteSetLocale,
	setLocale as setRuntimeLocale,
} from "@bittery/i18n/paraglide/runtime";
import {
	createElement,
	type ReactNode,
	useCallback,
	useEffect,
	useMemo,
	useRef,
	useState,
} from "react";
import type { LocaleRuntimeAdapter, LocaleStorageAdapter } from "../adapters";
import { type AppLocale, defaultLocale, isAppLocale } from "../index";
import {
	initializeLocale,
	persistLocaleSelection,
} from "../locale-persistence";
import { I18nContext, useI18n } from "./index";

export { useI18n };

let currentLocale: AppLocale = defaultLocale;
try {
	const locale = getLocale();
	if (isAppLocale(locale)) currentLocale = locale;
} catch {}

overwriteGetLocale(() => currentLocale);
overwriteSetLocale((next) => {
	currentLocale = isAppLocale(next) ? next : defaultLocale;
});

const runtime: LocaleRuntimeAdapter = {
	getLocale: () => currentLocale,
	setLocale: (locale, options) => setRuntimeLocale(locale, options),
};

const storage: LocaleStorageAdapter | undefined =
	typeof window === "undefined"
		? undefined
		: {
				// A browser that forbids storage throws. The language then lasts as long as the page.
				getItem: (key) => {
					try {
						return window.localStorage.getItem(key);
					} catch {
						return null;
					}
				},
				setItem: (key, value) => {
					try {
						window.localStorage.setItem(key, value);
					} catch {}
				},
			};

const detectLocale = () =>
	typeof window === "undefined" ? undefined : window.navigator.language;

/** For the screen reader and the browser. */
function nameLocale(locale: AppLocale) {
	if (typeof document !== "undefined") document.documentElement.lang = locale;
}

export function I18nProvider({ children }: { children: ReactNode }) {
	const [locale, setShown] = useState<AppLocale>(() => {
		nameLocale(currentLocale);
		return currentLocale;
	});
	/** Somebody was faster than the start, and their choice counts. */
	const hasChosen = useRef(false);
	useEffect(() => {
		let isMounted = true;
		void initializeLocale({ runtime, storage, detectLocale }).then((first) => {
			if (!isMounted || hasChosen.current) return;
			nameLocale(first);
			setShown(first);
		});
		return () => {
			isMounted = false;
		};
	}, []);
	const setLocale = useCallback(
		(next: AppLocale, { isStored = true }: { isStored?: boolean } = {}) => {
			hasChosen.current = true;
			nameLocale(next);
			setShown(next);
			void persistLocaleSelection({
				locale: next,
				runtime,
				storage: isStored ? storage : undefined,
			});
		},
		[],
	);
	const value = useMemo(() => ({ locale, setLocale, m }), [locale, setLocale]);
	return createElement(I18nContext.Provider, { value }, children);
}

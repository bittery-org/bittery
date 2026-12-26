import type { LocaleRuntimeAdapter, LocaleStorageAdapter } from "./adapters";
import { type AppLocale, localeStorageKey } from "./index";
import { resolveLocale } from "./locale-resolution";

export async function persistLocaleSelection(input: {
	locale: AppLocale;
	runtime: LocaleRuntimeAdapter;
	storage?: LocaleStorageAdapter;
}): Promise<void> {
	const { locale, runtime, storage } = input;

	// Apply runtime locale first so UI renders with the selected locale immediately.
	// Storage persistence can resolve asynchronously afterward.
	const runtimeResult = runtime.setLocale(locale, { reload: false });

	if (storage) {
		await storage.setItem(localeStorageKey, locale);
	}

	await runtimeResult;
}

export async function initializeLocale(input: {
	runtime: LocaleRuntimeAdapter;
	storage?: LocaleStorageAdapter;
	detectLocale?: () =>
		| string
		| null
		| undefined
		| Promise<string | null | undefined>;
}): Promise<AppLocale> {
	const { runtime, storage, detectLocale } = input;

	const storedLocale = storage ? await storage.getItem(localeStorageKey) : null;
	const browserLocale = detectLocale ? await detectLocale() : null;

	const resolvedLocale = resolveLocale({
		storedLocale,
		browserLocale,
	});

	// Only a language that somebody chose is stored.
	await runtime.setLocale(resolvedLocale, { reload: false });

	return resolvedLocale;
}

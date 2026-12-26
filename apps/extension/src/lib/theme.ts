/** Light or dark. The choice is in `localStorage`, so that it is there before the first picture. */

export type ThemePreference = "light" | "dark" | "system";

const KEY = "bittery-theme";

export function readStoredThemePreference(): ThemePreference {
	const stored = localStorage.getItem(KEY);
	return stored === "light" || stored === "dark" ? stored : "system";
}

/** Shows it at once, and keeps it for the next time. */
export function chooseTheme(preference: ThemePreference): void {
	localStorage.setItem(KEY, preference);
	applyTheme();
}

/** On a website the one of the website counts, if it has one. */
export function applyTheme(ofWebsite?: "light" | "dark" | null): void {
	const preference = ofWebsite ?? readStoredThemePreference();
	const isDark =
		preference === "dark" ||
		(preference === "system" &&
			matchMedia("(prefers-color-scheme: dark)").matches);
	document.documentElement.classList.toggle("dark", isDark);
	document.documentElement.style.colorScheme = isDark ? "dark" : "light";
}

/** Fully-qualified URL on the marketing site itself, e.g. for canonicals & OG tags. */
export function siteUrl(path = "/"): string {
	const base = (
		import.meta.env.VITE_MARKETING_URL ?? "https://bittery.com"
	).replace(/\/+$/, "");
	return new URL(path, base).toString();
}

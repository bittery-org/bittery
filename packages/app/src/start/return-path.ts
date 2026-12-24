/** Only for reading a path. Nothing is ever sent there. */
const APP_ORIGIN = "https://app.invalid";

/**
 * The page to open after unlocking or signing up, or `undefined` for the Dashboard.
 *
 * Anybody can write a link to `/login?redirect=…`, so only a path inside the app passes: no other
 * origin, no `//host`, no backslash, and none of them hidden behind any number of encodings.
 */
export function returnPath(requested: unknown): string | undefined {
	if (
		typeof requested !== "string" ||
		!requested.startsWith("/") ||
		requested.includes("\\")
	)
		return undefined;
	let url: URL;
	try {
		// Resolves `..` and drops the characters a browser ignores, so the checks see its result.
		url = new URL(requested, APP_ORIGIN);
	} catch {
		return undefined;
	}
	if (url.origin !== APP_ORIGIN || !staysInApp(url.pathname)) return undefined;
	return url.pathname + url.search + url.hash;
}

function staysInApp(pathname: string): boolean {
	let path = pathname;
	let decoded = decode(path);
	// A `%` that belongs to nothing.
	if (decoded === null) return false;
	while (decoded !== null) {
		if (path.includes("//") || path.includes("\\")) return false;
		if (decoded === path) return true;
		path = decoded;
		decoded = decode(path);
	}
	// The last round left a plain `%`, as in the tag "100%".
	return !path.includes("//") && !path.includes("\\");
}

function decode(path: string): string | null {
	try {
		return decodeURIComponent(path);
	} catch {
		return null;
	}
}

/**
 * The search parameters of `/login` and `/signup`. Whoever reads `redirect` gets a safe path. It is
 * always in the answer, because the router keeps what is missing in it as it came.
 */
export const returnPathSearch = (search: {
	redirect?: unknown;
}): { redirect?: string } => ({ redirect: returnPath(search.redirect) });

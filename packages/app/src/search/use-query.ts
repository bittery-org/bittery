import { useCallback, useState } from "react";

/** What somebody looks for. `null` means that nobody is searching and the page is there. */
export type Query = string | null;

/** The search ends as soon as somebody goes to another page. */
export function useQuery(pathname: string): [Query, (query: Query) => void] {
	const [search, setSearch] = useState<{ pathname: string; query: Query }>({
		pathname,
		query: null,
	});
	const setQuery = useCallback(
		(query: Query) => setSearch({ pathname, query }),
		[pathname],
	);
	const isHere = search.pathname === pathname;
	// Otherwise it would be there again for whoever comes back.
	if (!isHere) setQuery(null);
	return [isHere ? search.query : null, setQuery];
}

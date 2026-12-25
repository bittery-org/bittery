import { useState, useSyncExternalStore } from "react";
import type { Sorting } from "./arrange";
import type { Item } from "./items-provider";

/** More than this, and the Vault is what people look for first. */
const MANY_ITEMS = 100;
const MANY_VAULTS = 8;

const SORTINGS: readonly string[] = ["vault", "used", "name", "changed"];
const listeners = new Set<() => void>();
/** Holds the choice where the browser forbids storage. */
const chosen = new Map<string, Sorting>();

function read(key: string): Sorting | null {
	const known = chosen.get(key);
	if (known) return known;
	try {
		const stored = localStorage.getItem(key);
		return SORTINGS.includes(stored ?? "") ? (stored as Sorting) : null;
	} catch {
		return null;
	}
}

/**
 * How a list is sorted. This Device remembers it, apart for the list of everything and for one Vault,
 * where there is nothing to group by Vault.
 */
export function useSorting(
	where: "list" | "vault",
	counts: { items: number; vaults: number },
): [Sorting, (sorting: Sorting) => void] {
	const key = `bittery_sorting_${where}`;
	const stored = useSyncExternalStore(
		(listener) => {
			listeners.add(listener);
			return () => {
				listeners.delete(listener);
			};
		},
		() => read(key),
		() => null,
	);
	const isMuch = counts.items > MANY_ITEMS || counts.vaults > MANY_VAULTS;
	const start = where === "vault" ? "used" : isMuch ? "vault" : "name";
	const choose = (sorting: Sorting) => {
		chosen.set(key, sorting);
		try {
			localStorage.setItem(key, sorting);
		} catch {
			// It holds until the page is loaded again.
		}
		for (const listener of listeners) listener();
	};
	return [stored ?? start, choose];
}

type Times = Pick<Item, "lastUsedAt" | "updatedAt">;

interface Arrival {
	visit: string;
	items: readonly Item[];
	times: ReadonlyMap<string, Times>;
	usedAt: (item: Item) => string | null;
	changedAt: (item: Item) => string;
}

/** What this visit knows already stays, and the same visit with the same Items answers the same. */
function arrivalOf(
	items: readonly Item[],
	visit: string,
	last?: Arrival,
): Arrival {
	const known = last?.visit === visit ? last : null;
	const added = items.filter(({ id }) => !known?.times.has(id));
	if (known && added.length === 0) return { ...known, items };
	const times = new Map<string, Times>([
		...(known?.times ?? []),
		...added.map((item) => [item.id, item] as const),
	]);
	const timesOf = (item: Item): Times => times.get(item.id) ?? item;
	return {
		visit,
		items,
		times,
		usedAt: (item) => timesOf(item).lastUsedAt,
		changedAt: (item) => timesOf(item).updatedAt,
	};
}

/**
 * When Items were used and changed, as of the moment somebody came here. Rows keep their place while
 * somebody works with them, and only the next visit puts them where they belong now.
 */
export function useArrival(
	items: readonly Item[],
	visit: string,
): Pick<Arrival, "usedAt" | "changedAt"> {
	const [last, setLast] = useState(() => arrivalOf(items, visit));
	if (last.visit === visit && last.items === items) return last;
	const now = arrivalOf(items, visit, last);
	setLast(now);
	return now;
}

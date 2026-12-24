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

/**
 * When Items were used and changed, as of the moment somebody came here. Rows keep their place while
 * somebody works with them, and only the next visit puts them where they belong now.
 */
export function useArrival(items: readonly Item[], visit: string) {
	const [last, setLast] = useState({ visit, times: new Map<string, Times>() });
	const now = last.visit === visit ? last : { visit, times: new Map() };
	if (now !== last) setLast(now);
	for (const { id, lastUsedAt, updatedAt } of items)
		if (!now.times.has(id)) now.times.set(id, { lastUsedAt, updatedAt });
	const timesOf = (item: Item): Times => now.times.get(item.id) ?? item;
	return {
		usedAt: (item: Item) => timesOf(item).lastUsedAt,
		changedAt: (item: Item) => timesOf(item).updatedAt,
	};
}

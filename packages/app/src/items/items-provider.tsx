import type {
	RuntimeItemsView,
	RuntimeListItem,
	RuntimeVaultOption,
} from "@bittery/client-runtime/presentation";
import { useRuntimeItemsView } from "@bittery/client-runtime/react";
import { forgetPictures } from "@bittery/ui";
import {
	createContext,
	type ReactNode,
	useContext,
	useEffect,
	useMemo,
	useState,
} from "react";
import { sortedVaults } from "../vaults/vault-look";
import { latestFirst } from "./arrange";
import { ItemNames } from "./item-names";
import { TagAddresses } from "./tag-addresses";
import { rankTags, tagColor } from "./tags";

export type Item = RuntimeListItem;

export interface Items extends RuntimeItemsView {
	vaultById: ReadonlyMap<string, RuntimeVaultOption>;
	/** In the order in which people look for them. */
	sortedVaults: readonly RuntimeVaultOption[];
	/** The ones that were used here, the last one first. */
	recentVaultIds: readonly string[];
	/** How many Items each Vault has. One without any is not in it. */
	countIn: ReadonlyMap<string, number>;
	/** The most used first. */
	tags: readonly string[];
	tagColor: (tag: string) => number;
	tagAddresses: TagAddresses;
	/** How each Item is told apart from others with the same name. */
	names: ItemNames;
}

const ItemsContext = createContext<Items | null>(null);

/**
 * What the unlocked Account holds, once for all of the app. Core answers with everything at a time, so
 * whatever has to look at every Item does it here and only when something has changed.
 */
export function ItemsProvider({ children }: { children: ReactNode }) {
	const view = useRuntimeItemsView();
	const [tagAddresses] = useState(() => new TagAddresses());
	// This goes with a Lock, a Sign-out and the change to another Account.
	useEffect(() => forgetPictures, []);
	const items = useMemo((): Items => {
		const tags = rankTags(view.items);
		const countIn = new Map<string, number>();
		for (const { vaultId } of view.items)
			countIn.set(vaultId, (countIn.get(vaultId) ?? 0) + 1);
		return {
			...view,
			vaultById: new Map(view.vaults.map((vault) => [vault.id, vault])),
			sortedVaults: sortedVaults(view.vaults),
			recentVaultIds: view.vaults
				.filter(({ lastUsedAt }) => lastUsedAt !== null)
				.sort((a, b) => latestFirst(a.lastUsedAt, b.lastUsedAt))
				.map(({ id }) => id),
			countIn,
			tags,
			tagColor,
			tagAddresses,
			names: new ItemNames(view.items),
		};
	}, [view, tagAddresses]);
	return (
		<ItemsContext.Provider value={items}>{children}</ItemsContext.Provider>
	);
}

/**
 * The Item in a form stays in the lists as it was when the form opened. What somebody writes belongs to
 * that, whatever another Device does with the Item meanwhile. One whose new link is on the page only stays
 * if it is gone, because the link stands nowhere else.
 */
export function ItemsWithOpened({
	opened,
	shared,
	children,
}: {
	opened: Item | null;
	shared: Item | null;
	children: ReactNode;
}) {
	const items = useItems();
	const shown = useMemo((): Items => {
		const kept = opened ?? shared;
		if (!kept) return items;
		const { listedItems } = items;
		const isListed = listedItems.some(({ id }) => id === kept.id);
		if (isListed && !opened) return items;
		return {
			...items,
			listedItems: isListed
				? listedItems.map((item) => (item.id === kept.id ? kept : item))
				: [...listedItems, kept],
		};
	}, [items, opened, shared]);
	return (
		<ItemsContext.Provider value={shown}>{children}</ItemsContext.Provider>
	);
}

export function useItems(): Items {
	const items = useContext(ItemsContext);
	if (!items) throw new Error("A page needs an ItemsProvider above it.");
	return items;
}

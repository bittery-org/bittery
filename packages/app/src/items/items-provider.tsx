import type {
	RuntimeItemsView,
	RuntimeListItem,
	RuntimeVaultOption,
} from "@bittery/client-runtime/presentation";
import { useRuntimeItemsView } from "@bittery/client-runtime/react";
import {
	createContext,
	type ReactNode,
	useContext,
	useMemo,
	useState,
} from "react";
import { sortedVaults } from "../vaults/vault-look";
import { latestFirst } from "./arrange";
import { ItemNames } from "./item-names";
import { rankTags, TagColors } from "./tags";

export type Item = RuntimeListItem;

export interface Items extends RuntimeItemsView {
	vaultById: ReadonlyMap<string, RuntimeVaultOption>;
	/** In the order in which people look for them. */
	sortedVaults: readonly RuntimeVaultOption[];
	/** The ones that were used here, the last one first. */
	recentVaultIds: readonly string[];
	/** The most used first. */
	tags: readonly string[];
	tagColor: (tag: string) => number;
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
	const [colors] = useState(() => new TagColors());
	const items = useMemo((): Items => {
		const tags = rankTags(view.items);
		colors.add(tags);
		return {
			...view,
			vaultById: new Map(view.vaults.map((vault) => [vault.id, vault])),
			sortedVaults: sortedVaults(view.vaults),
			recentVaultIds: view.vaults
				.filter(({ lastUsedAt }) => lastUsedAt !== null)
				.sort((a, b) => latestFirst(a.lastUsedAt, b.lastUsedAt))
				.map(({ id }) => id),
			tags,
			tagColor: (tag) => colors.of(tag),
			names: new ItemNames(view.items),
		};
	}, [view, colors]);
	return (
		<ItemsContext.Provider value={items}>{children}</ItemsContext.Provider>
	);
}

/**
 * The Item in a form stays in the lists as it was when the form opened. What somebody writes belongs to
 * that, whatever another Device does with the Item meanwhile.
 */
export function ItemsWithOpened({
	opened,
	children,
}: {
	opened: Item | null;
	children: ReactNode;
}) {
	const items = useItems();
	const shown = useMemo((): Items => {
		if (!opened) return items;
		const { listedItems } = items;
		const isListed = listedItems.some(({ id }) => id === opened.id);
		return {
			...items,
			listedItems: isListed
				? listedItems.map((item) => (item.id === opened.id ? opened : item))
				: [...listedItems, opened],
		};
	}, [items, opened]);
	return (
		<ItemsContext.Provider value={shown}>{children}</ItemsContext.Provider>
	);
}

export function useItems(): Items {
	const items = useContext(ItemsContext);
	if (!items) throw new Error("A page needs an ItemsProvider above it.");
	return items;
}

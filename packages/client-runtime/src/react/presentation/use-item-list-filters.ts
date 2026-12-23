import type { ItemCategory } from "@bittery/api-contract";
import { useMemo, useState } from "react";

export type ItemListCategoryFilter = "all" | ItemCategory;
export type ItemListSortField = "title" | "createdAt" | "updatedAt";
export type ItemListSortDirection = "asc" | "desc";

export interface ItemListFilterable {
	title: string;
	category: ItemCategory;
	createdAt: string;
	updatedAt: string;
	favorite?: boolean;
	username?: string;
	url?: string;
	email?: string;
	notes?: string;
	note?: string;
}

/** What the person searches, filters and sorts by, and the Items that are left. Favorites come first. */
export function useItemListFilters<TItem extends ItemListFilterable>(
	items: readonly TItem[],
) {
	const [searchQuery, setSearchQuery] = useState("");
	const [categoryFilter, setCategoryFilter] =
		useState<ItemListCategoryFilter>("all");
	const [sortField, setSortField] = useState<ItemListSortField>("updatedAt");
	const [sortDirection, setSortDirection] =
		useState<ItemListSortDirection>("desc");
	const query = searchQuery.trim().toLowerCase();

	const { favoriteItems, regularItems } = useMemo(() => {
		const compare = (a: TItem, b: TItem) =>
			sortField === "title"
				? a.title.localeCompare(b.title, undefined, { sensitivity: "base" })
				: Date.parse(a[sortField]) - Date.parse(b[sortField]);
		const found = items
			.filter(
				(item) =>
					(categoryFilter === "all" || item.category === categoryFilter) &&
					(query === "" ||
						[
							item.title,
							item.username,
							item.url,
							item.email,
							item.notes,
							item.note,
						].some((field) => field?.toLowerCase().includes(query))),
			)
			.sort((a, b) =>
				sortDirection === "asc" ? compare(a, b) : compare(b, a),
			);
		return {
			favoriteItems: found.filter((item) => item.favorite),
			regularItems: found.filter((item) => !item.favorite),
		};
	}, [items, categoryFilter, query, sortField, sortDirection]);
	const filteredItems = useMemo(
		() => [...favoriteItems, ...regularItems],
		[favoriteItems, regularItems],
	);

	return {
		searchQuery,
		setSearchQuery,
		categoryFilter,
		setCategoryFilter,
		sortField,
		setSortField,
		sortDirection,
		setSortDirection,
		filteredItems,
		favoriteItems,
		regularItems,
		hasActiveFilters: query !== "" || categoryFilter !== "all",
	};
}

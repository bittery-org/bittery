import "../../testing/jsdom-preload";
import { expect, test } from "bun:test";
import { act, renderHook } from "@testing-library/react";
import { useAvailableTags } from "./use-available-tags";
import { useItemCounts } from "./use-item-counts";
import { useItemListFilters } from "./use-item-list-filters";

const item = (
	title: string,
	day: number,
	more: { [field: string]: unknown; tags?: string[] } = {},
) => ({
	title,
	category: "login" as const,
	createdAt: `2026-01-0${10 - day}T00:00:00Z`,
	updatedAt: `2026-01-0${day}T00:00:00Z`,
	favorite: false,
	vaultId: "vault-1",
	...more,
});
const ITEMS = [
	item("beta", 1, { username: "Ann@Example.com", tags: ["work", "mail"] }),
	item("Alpha", 3, { tags: ["work"] }),
	item("gamma", 2, {
		favorite: true,
		category: "secure-note",
		vaultId: "vault-2",
	}),
];

test("favorites stay first in every order, and the newest change leads", () => {
	const { result } = renderHook(() => useItemListFilters(ITEMS));
	const titles = () => result.current.filteredItems.map(({ title }) => title);
	expect(titles()).toEqual(["gamma", "Alpha", "beta"]);
	expect(result.current.hasActiveFilters).toBe(false);

	act(() => result.current.setSortField("title"));
	expect(titles()).toEqual(["gamma", "beta", "Alpha"]);
	act(() => result.current.setSortDirection("asc"));
	expect(titles()).toEqual(["gamma", "Alpha", "beta"]);
	act(() => result.current.setSortField("createdAt"));
	expect(titles()).toEqual(["gamma", "Alpha", "beta"]);
	expect(result.current.favoriteItems.map(({ title }) => title)).toEqual([
		"gamma",
	]);
});

test("the search ignores case and looks into the fields, within one category", () => {
	const { result } = renderHook(() => useItemListFilters(ITEMS));
	const titles = () => result.current.filteredItems.map(({ title }) => title);
	act(() => result.current.setSearchQuery("  ann@example "));
	expect(titles()).toEqual(["beta"]);
	expect(result.current.hasActiveFilters).toBe(true);
	act(() => result.current.setCategoryFilter("secure-note"));
	expect(titles()).toEqual([]);
	act(() => result.current.setSearchQuery(" "));
	expect(titles()).toEqual(["gamma"]);
});

test("tags and counts describe the whole list, and loading is not zero", () => {
	expect(renderHook(() => useAvailableTags(ITEMS)).result.current).toEqual([
		"mail",
		"work",
	]);
	expect(renderHook(() => useItemCounts(ITEMS)).result.current).toEqual({
		total: 3,
		favorites: 1,
		byVault: { "vault-1": 2, "vault-2": 1 },
	});
	expect(
		renderHook(() => useItemCounts(undefined)).result.current,
	).toBeUndefined();
});

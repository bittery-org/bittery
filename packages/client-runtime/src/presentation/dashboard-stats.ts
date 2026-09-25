import type { RuntimeItemsView } from "./items";

/** The Dashboard's counts, derived from the local Replica so they hold offline. */
export interface DashboardStats {
	/** Every Vault this Account holds, empty ones included. */
	readonly vaultCount: number;
	/** Items outside the Trash, across every Vault. */
	readonly itemCount: number;
}

/**
 * Counts what the Items view already holds. The view keeps deleted Items in
 * `trashedItems`, so the ordinary list is the non-deleted count; a view that is not ready
 * holds nothing and counts nothing.
 */
export function deriveDashboardStats(
	view: Pick<RuntimeItemsView, "items" | "vaults">,
): DashboardStats {
	return { vaultCount: view.vaults.length, itemCount: view.items.length };
}

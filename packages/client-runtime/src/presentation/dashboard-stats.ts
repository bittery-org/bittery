import type { AccountDisplayIdentity } from "../../generated/runtime-protocol/contract";
import type { RuntimeItemsView, RuntimeVaultOption } from "./items";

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

/** One Vault on the Dashboard with its own count of Items outside the Trash. */
export interface DashboardVault {
	readonly vault: RuntimeVaultOption;
	readonly itemCount: number;
}

/**
 * Every Vault in the view's order, each with the non-deleted Items it holds. An Item whose
 * Vault the view does not carry counts nowhere rather than in a guessed Vault.
 */
export function deriveDashboardVaults(
	view: Pick<RuntimeItemsView, "items" | "vaults">,
): DashboardVault[] {
	const counts = new Map<string, number>();
	for (const item of view.items)
		counts.set(item.vaultId, (counts.get(item.vaultId) ?? 0) + 1);
	return view.vaults.map((vault) => ({
		vault,
		itemCount: counts.get(vault.id) ?? 0,
	}));
}

/**
 * The Dashboard's Team indicator: one when the Account's display identity names a Team.
 * It reads the identity the Runtime already publishes, so it holds offline.
 */
export function dashboardTeamCount(
	identity: Pick<AccountDisplayIdentity, "teamName"> | null | undefined,
): number {
	return identity?.teamName ? 1 : 0;
}

import { useMemo } from "react";

export interface VaultItemCounts {
	readonly total: number;
	readonly favorites: number;
	/** By Vault id. A Vault without Items is absent. */
	readonly byVault: Readonly<Record<string, number>>;
}

/** The counts beside the Vaults, or nothing while the Items still load: that is not zero. */
export function useItemCounts(
	items:
		| readonly { readonly vaultId: string; readonly favorite: boolean }[]
		| undefined,
): VaultItemCounts | undefined {
	return useMemo(() => {
		if (!items) return undefined;
		const byVault: Record<string, number> = {};
		for (const { vaultId } of items)
			byVault[vaultId] = (byVault[vaultId] ?? 0) + 1;
		return {
			total: items.length,
			favorites: items.filter((item) => item.favorite).length,
			byVault,
		};
	}, [items]);
}

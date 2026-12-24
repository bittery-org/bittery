import type { Item } from "../items/items-provider";

/**
 * How many passwords somebody could see in these Vaults, and with them every Item elsewhere that has
 * one of these passwords as well. Afterwards Core lists the same ones as those of a former Member.
 */
export function countPasswordsSeen(
	items: readonly Item[],
	trashedItems: readonly Item[],
	vaultIds: readonly string[],
): number {
	const seen = new Set(
		[...items, ...trashedItems]
			.filter(({ vaultId }) => vaultIds.includes(vaultId))
			.map(({ password }) => password),
	);
	return items.filter(({ password }) => password && seen.has(password)).length;
}

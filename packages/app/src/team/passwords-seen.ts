import type { Item } from "../items/items-provider";

/**
 * How many passwords somebody could see in these Vaults, and with them every Item elsewhere that has
 * one of these passwords as well.
 */
export function countPasswordsSeen(
	items: readonly Item[],
	vaultIds: readonly string[],
): number {
	const logins = items.filter(({ password }) => password);
	const seen = new Set(
		logins
			.filter(({ vaultId }) => vaultIds.includes(vaultId))
			.map(({ password }) => password),
	);
	return logins.filter(({ password }) => seen.has(password)).length;
}

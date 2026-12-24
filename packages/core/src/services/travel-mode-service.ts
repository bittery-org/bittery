import type { TravelModeConfig, VaultKeyData } from "@bittery/storage/types";

export interface TravelModeServerResponse {
	enabled: boolean;
	stayingVaultIds: readonly string[];
}

export interface TravelModeApiClient {
	travelMode: {
		get: () => Promise<{ data: TravelModeServerResponse }>;
	};
}

export interface TravelModeItem {
	vaultId: string;
}

/**
 * The Server names only what stays, and sends nothing of any other Vault. So what goes is the rest of
 * what is here.
 */
export function mapTravelModeResponse(
	{ enabled, stayingVaultIds }: TravelModeServerResponse,
	vaultIdsHere: readonly string[],
): TravelModeConfig {
	return {
		enabled,
		hiddenVaultIds: enabled
			? vaultIdsHere.filter((id) => !stayingVaultIds.includes(id))
			: [],
		updatedAt: Date.now(),
	};
}

export function isVaultHidden(
	config: TravelModeConfig | null | undefined,
	vaultId: string,
): boolean {
	if (!config?.enabled) {
		return false;
	}
	return config.hiddenVaultIds.includes(vaultId);
}

export function filterVaultKeys<T extends VaultKeyData>(
	vaultKeys: T[],
	config: TravelModeConfig | null | undefined,
): T[] {
	if (!config?.enabled) {
		return vaultKeys;
	}
	const hidden = new Set(config.hiddenVaultIds);
	return vaultKeys.filter((vaultKey) => !hidden.has(vaultKey.vaultId));
}

export function filterItemsByTravelMode<T extends TravelModeItem>(
	items: T[],
	config: TravelModeConfig | null | undefined,
): T[] {
	if (!config?.enabled) {
		return items;
	}
	const hidden = new Set(config.hiddenVaultIds);
	return items.filter((item) => !hidden.has(item.vaultId));
}

export function shouldCacheVaultForTravelMode(
	vaultId: string,
	config: TravelModeConfig | null | undefined,
): boolean {
	return !isVaultHidden(config, vaultId);
}

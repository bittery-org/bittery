import type { AccountStore, ItemCache } from "@bittery/storage";
import type { AccountResolver } from "./account-resolver";
import { getTravelModeEnforcer } from "./travel-mode-enforcer";
import type { TravelModeApiClient } from "./travel-mode-service";
import type { VaultRepository } from "./vault-repository";
import { type ApiVaultClient, refreshVaultKeys } from "./vault-service";

export interface TravelModeSyncEvent {
	type: string;
}

export interface TravelModeSyncRestoreOptions {
	apiClient: ApiVaultClient & TravelModeApiClient;
	accounts: AccountResolver;
}

export async function restoreAfterTravelModeDisabled(
	accountId: string,
	storage: AccountStore,
	repository: VaultRepository,
	{
		apiClient,
		accounts,
	}: { apiClient: ApiVaultClient; accounts: AccountResolver },
): Promise<void> {
	await refreshVaultKeys(apiClient, storage, accountId);

	const vaultKeys = await storage.getVaultKeys(accountId);
	if (vaultKeys) {
		await repository.syncVaultKeys(vaultKeys, accountId);
	}

	const { accountsInfo } = await accounts.resolveAccounts();
	const account = accountsInfo.find(
		(candidate) => candidate.accountId === accountId,
	);
	if (account) {
		await repository.refreshFromServer([account]);
	}
}

export async function handleTravelModeSyncEvent(
	event: TravelModeSyncEvent,
	accountId: string,
	storage: AccountStore,
	itemCache: ItemCache,
	repository?: VaultRepository,
	restoreOptions?: TravelModeSyncRestoreOptions,
): Promise<void> {
	// The event only says that something changed.
	if (event.type !== "travel_mode_updated" || !restoreOptions) {
		return;
	}

	const enforcer = getTravelModeEnforcer(storage, itemCache, repository);
	const wasEnabled = enforcer.isEnabled(accountId);
	const config = await enforcer.fetchFromServer(
		accountId,
		restoreOptions.apiClient,
	);

	if (wasEnabled && !config.enabled && repository) {
		await restoreAfterTravelModeDisabled(
			accountId,
			storage,
			repository,
			restoreOptions,
		);
	}
}

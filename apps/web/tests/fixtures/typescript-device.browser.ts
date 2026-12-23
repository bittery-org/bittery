// Desktop and the Extension still open an Account with the TypeScript client. Until both have moved to
// Core (66 and 76), this proves that they can open what Core creates.
import {
	performSRPLogin,
	storeLoginSessionOwned,
} from "../../../../packages/core/src/services/auth-service";
import { createVaultCrypto } from "../../../../packages/core/src/services/vault-crypto";
import { createWasmCryptoPort } from "../../../../packages/crypto/port/src/adapters/wasm";
import {
	createAccountApiClient,
	createApiClientForServer,
} from "../../../../packages/shared/src/api-client-factory";
import {
	createAccountStore,
	createItemCache,
} from "../../../../packages/storage/src";
import {
	createInMemoryPlatformPort,
	createInMemoryRecordPort,
} from "../../../../packages/storage/src/testing/in-memory-port";
import { getServerUrl } from "../../src/lib/auth-server";
import type { TestUser } from "./auth";

/** Signs in, opens every key of the Account and answers how many Vault keys that were. */
export async function openEveryKey(user: TestUser): Promise<number> {
	const crypto = createWasmCryptoPort();
	const storage = createAccountStore({
		port: createInMemoryPlatformPort(),
		crypto,
	});
	const itemCache = createItemCache({ port: createInMemoryRecordPort() });
	await storage.initialize();
	await itemCache.initialize();
	const server = {
		serverUrl: getServerUrl(),
		insecureTransportConfirmed: true,
	};
	const login = await performSRPLogin(
		{ ...user, ...server },
		{
			crypto,
			storage,
			apiClient: createApiClientForServer(server.serverUrl, undefined, server),
		},
	);
	const accountId = await storeLoginSessionOwned(
		login,
		user.secretKey,
		storage,
		itemCache,
		crypto,
		user.email,
		server,
	);
	const vaultCrypto = createVaultCrypto({ crypto, storage });
	const masterUnlockKey = await storage.getMasterUnlockKey(accountId);
	if (!masterUnlockKey) throw new Error("The Device has no keys");
	const privateKey = await vaultCrypto.decryptPrivateKey(
		login.user.encryptedPrivateKey ?? "",
		masterUnlockKey,
	);
	if (!privateKey.startsWith("-----BEGIN PRIVATE KEY-----"))
		throw new Error("The private key did not open");
	const api = createAccountApiClient(
		login.token,
		server.serverUrl,
		undefined,
		undefined,
		server,
	);
	const { data: vaults } = await api.vaults.list();
	for (const { id: vaultId } of vaults)
		if (
			!(await vaultCrypto.getVaultKey({
				vaultId,
				accountId,
				userId: login.user.id,
			}))
		)
			throw new Error("A Vault key is missing");
	return vaults.length;
}

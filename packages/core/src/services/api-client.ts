/**
 * Single home for building account-scoped API clients from stored credentials.
 *
 * - `createStoredAccountApiClient` — session-refreshing, reading the auth token and
 *   server URL from `storage`. Its `getSessionSnapshot` (the stored token and session
 *   timing) becomes `createSessionRefreshingApiClient`'s `getAccountSnapshot`, and its
 *   `storeRefreshedSession` writes a refreshed token and session metadata back to
 *   `storage`, so the client can silently refresh an expiring session. Used by any
 *   long-lived flow (item/vault operations, account metadata sync, biometric unlock).
 * - `createStoredAccountUnlockApiClient` — sessionless, for Quick Unlock, which runs
 *   before a session exists, so there is nothing to refresh against.
 */

import {
	createAccountApiClient,
	createApiClientForServer,
	getDefaultServerUrl,
} from "@bittery/shared/api-client-factory";
import type { AccountStore } from "@bittery/storage";

export type DefaultApiClient = ReturnType<typeof createAccountApiClient>;

/**
 * Builds a session-refreshing API client for `accountId` from stored
 * credentials. Returns `null` when there is no stored auth token.
 */
export async function createStoredAccountApiClient(
	storage: AccountStore,
	accountId: string,
	clientId?: string,
): Promise<DefaultApiClient | null> {
	const [authToken, serverUrl] = await Promise.all([
		storage.getAuthToken(accountId),
		storage.getServerUrl(accountId),
	]);

	if (!authToken) {
		return null;
	}

	const resolvedServerUrl = serverUrl || getDefaultServerUrl();
	return createAccountApiClient(authToken, resolvedServerUrl, clientId, {
		accountId,
		getSessionSnapshot: async () => {
			const [token, sessionData] = await Promise.all([
				storage.getAuthToken(accountId),
				storage.getStoredSessionData(accountId),
			]);
			return {
				token,
				issuedAt: sessionData?.createdAt ?? null,
				expiresAt: sessionData?.expiresAt ?? null,
			};
		},
		storeRefreshedSession: async ({ token, sessionId, expiresAt }) => {
			await storage.storeAuthToken(token, accountId);
			await storage.updateStoredSessionMetadata(accountId, {
				sessionId,
				expiresAt,
			});
		},
		getInsecureTransportConfirmed: async () =>
			(await storage.getAccountMetadata(accountId))
				?.insecureTransportConfirmed === true,
		appPlatform: storage.platform,
	});
}

/**
 * Builds the unauthenticated client a password-only Quick Unlock ceremony talks to.
 *
 * The previous token is deliberately ignored even when still valid: Quick Unlock always runs
 * `startLogin`/`finishLogin` against this Account's stored Server URL and HTTP consent, then
 * installs the newly issued Session.
 */
export async function createStoredAccountUnlockApiClient(
	storage: AccountStore,
	accountId: string,
): Promise<DefaultApiClient> {
	const [account, serverUrl] = await Promise.all([
		storage.getAccountMetadata(accountId),
		storage.getServerUrl(accountId),
	]);
	if (!serverUrl) {
		throw new Error("Quick Unlock requires the Account's stored Server URL.");
	}
	const metadata = {
		insecureTransportConfirmed: account?.insecureTransportConfirmed === true,
	};

	return createApiClientForServer(serverUrl, undefined, metadata);
}

export { createAccountApiClient, createApiClientForServer };

import {
	type ApiClient,
	type ApiClientPlatform,
	type ApiFetch,
	createApiClient,
} from "@bittery/api-contract";
import { createSessionRefreshingApiClient } from "./api-session-refresh";
import { resolveInsecureTransportPolicy } from "./server-transport-policy";
import { NO_SERVER_URL, normalizeServerUrl } from "./server-url";
import type { RefreshResult, SessionSnapshot } from "./session-refresh";

export interface AccountApiClientMetadataOptions {
	clientPlatform?: string;
	clientVersion?: string;
	insecureTransportConfirmed?: boolean;
	fetch?: ApiFetch;
}

export interface AccountSessionRefreshOptions {
	accountId?: string;
	getSessionSnapshot: () => Promise<SessionSnapshot>;
	storeRefreshedSession: (session: RefreshResult) => Promise<void>;
	thresholdRatio?: number;
	appPlatform?: string;
	getInsecureTransportConfirmed?: () => Promise<boolean>;
}

function getRuntimeClientId(): string | undefined {
	const globalClientId = (globalThis as { __BITTERY_SYNC_CLIENT_ID__?: string })
		.__BITTERY_SYNC_CLIENT_ID__;
	if (globalClientId) return globalClientId;
	if (typeof window === "undefined") return undefined;

	try {
		return window.sessionStorage.getItem("bittery_sync_client_id") ?? undefined;
	} catch {
		return undefined;
	}
}

function createClientId(): string {
	if (globalThis.crypto?.randomUUID) return globalThis.crypto.randomUUID();
	return `00000000-0000-4000-8000-${Date.now().toString(16).padStart(12, "0")}`;
}

function resolveClientId(clientId?: string): string {
	const resolved = clientId ?? getRuntimeClientId() ?? createClientId();
	if (typeof window !== "undefined" && !getRuntimeClientId()) {
		try {
			window.sessionStorage.setItem("bittery_sync_client_id", resolved);
		} catch {
			// The generated ID remains valid for this process when storage is unavailable.
		}
	}
	return resolved;
}

function normalizePlatform(value?: string): ApiClientPlatform {
	if (value === "desktop" || value === "extension" || value === "web") {
		return value;
	}
	return "web";
}

function getClientVersion(value?: string): string {
	const processEnv = (
		globalThis as { process?: { env?: Record<string, string | undefined> } }
	).process?.env;
	return (
		value ??
		import.meta.env?.VITE_APP_VERSION ??
		processEnv?.VITE_APP_VERSION ??
		"0.0.0"
	);
}

/**
 * `VITE_SERVER_URL` in development. Otherwise a web page uses the Server it was loaded from, and
 * nobody else has a default: Desktop and the Extension ask for the address.
 */
export function getDefaultServerUrl(): string {
	const configuredServerUrl = import.meta.env?.VITE_SERVER_URL;
	if (configuredServerUrl?.trim()) {
		return resolveServerUrl(configuredServerUrl);
	}
	const processServerUrl = (
		globalThis as { process?: { env?: Record<string, string | undefined> } }
	).process?.env?.VITE_SERVER_URL;
	if (processServerUrl?.trim()) {
		return resolveServerUrl(processServerUrl);
	}
	const windowOrigin =
		typeof window !== "undefined" ? window.location?.origin : null;
	return windowOrigin?.startsWith("http")
		? resolveServerUrl(windowOrigin)
		: NO_SERVER_URL;
}

function resolveServerUrl(serverUrl?: string | null): string {
	if (!serverUrl) return getDefaultServerUrl();
	const normalized = normalizeServerUrl(serverUrl, {
		operatorEnabled: true,
		accountConfirmed: true,
	});
	if (!normalized) {
		throw new TypeError(
			"Server URL is invalid or remote HTTP transport is not authorized.",
		);
	}
	return normalized;
}

export function createAccountApiClient(
	authToken: string,
	serverUrl?: string | null,
	clientId?: string,
	sessionRefresh?: AccountSessionRefreshOptions,
	metadata?: AccountApiClientMetadataOptions,
): ApiClient {
	const insecureTransportConfirmed =
		metadata?.insecureTransportConfirmed === true;
	const resolvedServerUrl = resolveServerUrl(serverUrl);
	const resolvedClientId = resolveClientId(clientId);
	const clientPlatform = normalizePlatform(
		metadata?.clientPlatform ?? sessionRefresh?.appPlatform,
	);
	const clientVersion = getClientVersion(metadata?.clientVersion);
	return sessionRefresh
		? createSessionRefreshingApiClient({
				defaultServerUrl: resolvedServerUrl,
				getAccountSnapshot: async (originAccountId) => {
					if (originAccountId && originAccountId !== sessionRefresh.accountId) {
						return null;
					}
					return {
						...(await sessionRefresh.getSessionSnapshot()),
						accountId:
							sessionRefresh.accountId ?? `${resolvedServerUrl}:${authToken}`,
						serverUrl: resolvedServerUrl,
						insecureTransportConfirmed:
							(await sessionRefresh.getInsecureTransportConfirmed?.()) ??
							insecureTransportConfirmed,
					};
				},
				storeRefreshedSession: (_snapshot, session) =>
					sessionRefresh.storeRefreshedSession(session),
				getClientId: async () => resolvedClientId,
				clientPlatform,
				clientVersion,
			})
		: createApiClient({
				serverUrl: resolvedServerUrl,
				authorizeInsecureTransport: () =>
					resolveInsecureTransportPolicy({
						serverUrl: resolvedServerUrl,
						accountConfirmed: insecureTransportConfirmed,
					}),
				supportedApiMajors: [1],
				getAccessToken: () => authToken,
				getClientMetadata: () => ({
					id: resolvedClientId,
					platform: clientPlatform,
					version: clientVersion,
				}),
			});
}

export function createApiClientForServer(
	serverUrl: string,
	clientId?: string,
	metadata?: AccountApiClientMetadataOptions,
): ApiClient {
	const insecureTransportConfirmed =
		metadata?.insecureTransportConfirmed === true;
	const resolvedServerUrl = resolveServerUrl(serverUrl);
	const resolvedClientId = resolveClientId(clientId);
	return createApiClient({
		serverUrl: resolvedServerUrl,
		fetch: metadata?.fetch,
		authorizeInsecureTransport: () =>
			resolveInsecureTransportPolicy({
				serverUrl: resolvedServerUrl,
				accountConfirmed: insecureTransportConfirmed,
				fetch: metadata?.fetch,
			}),
		supportedApiMajors: [1],
		getClientMetadata: () => ({
			id: resolvedClientId,
			platform: normalizePlatform(metadata?.clientPlatform),
			version: getClientVersion(metadata?.clientVersion),
		}),
	});
}

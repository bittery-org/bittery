import { isUnauthorizedApiError } from "@bittery/api-contract";
import { RuntimeRequestError } from "@bittery/client-runtime/client";
import {
	errorText,
	isConnectionRequired,
} from "@bittery/client-runtime/presentation";
import { m } from "@bittery/i18n/paraglide/messages";
import { ApiProvider } from "@bittery/shared/api";
import { createSessionRefreshingApiClient } from "@bittery/shared/api-session-refresh";
import { getOrCreateClientId } from "@bittery/sync";
import { toast } from "@bittery/ui";
import { createRouter as createTanStackRouter } from "@tanstack/react-router";
import { PendingLoader } from "./components/loader";
import { StorageAvailabilityBoundary } from "./components/storage-availability-boundary";
import { getServerUrl } from "./lib/auth-server";
import {
	initializeStorage,
	lockRejectedAccountSession,
	storage,
} from "./lib/storage";
import "./index.css";

import { RuntimeProvider } from "@bittery/client-runtime/react";
import {
	MutationCache,
	QueryCache,
	QueryClient,
	QueryClientProvider,
} from "@tanstack/react-query";
import { webRuntimeClient as runtimeClient } from "./lib/web-runtime-client";
import { AccountRuntimeProvider } from "./providers/account-runtime-provider";
import { I18nProvider } from "./providers/i18n-provider";
import { WebPlatformProvider } from "./providers/platform-provider";
import { TransitionalSyncProvider } from "./providers/transitional-sync-provider";
import { routeTree } from "./routeTree.gen";

let isHandlingAuthError = false;

async function handleUnauthorizedError(originAccountId: string | null) {
	if (isHandlingAuthError) return;

	// Don't handle unauthorized errors on public routes — avoids infinite reload loop
	// when sync or other background queries fire without a valid token
	if (window.location.pathname === "/login") return;
	if (!originAccountId) {
		toast.error(m.toast_auth_session_lock_failed());
		return;
	}
	// A 401 on a request that carried no credential is not a rejected Session. The Runtime
	// owns the Session on its own path and this store holds no token at all, so locking here
	// would discard a Sign-in that succeeded. The transitional query still fails; it just no
	// longer takes the signed-in Account down with it.
	if (!(await storage.getAuthToken(originAccountId))) return;

	isHandlingAuthError = true;

	// A rejected Server Session requires online reauthentication, not a local Sign-out.
	// Keep Device-bound Quick Unlock inputs so the login route can ask only for a password.
	lockRejectedAccountSession(originAccountId)
		.then((outcome) => {
			if (outcome.failures.length > 0 || !outcome.targetPresent) {
				throw new Error(
					"Web session reauthentication did not complete safely",
					{
						cause: outcome.failures,
					},
				);
			}
			return outcome;
		})
		.then(() => {
			queryClient.clear();
			toast.error(m.toast_auth_session_expired());
			window.location.href = "/login";
		})
		// Without this reset one rejection pins the latch and every later 401 is dropped.
		.catch(() => {
			toast.error(m.toast_auth_session_lock_failed());
			isHandlingAuthError = false;
		});
}

export const queryClient = new QueryClient({
	queryCache: new QueryCache({
		onError: (error, query) => {
			// An unreachable Server behind a Runtime read already renders its own
			// offline-unavailable state, some pages show every error in place of their
			// content, and `SessionEndedNotice` asks for the password; a toast would only
			// repeat it.
			if (
				query.meta?.showsOwnError === true ||
				isUnauthorizedApiError(error) ||
				isConnectionRequired(error) ||
				(error instanceof RuntimeRequestError &&
					error.code === "AUTHENTICATION_REQUIRED")
			) {
				return;
			}
			toast.error(errorText(error), {
				action: {
					label: m.server_read_retry(),
					onClick: () => {
						queryClient.invalidateQueries();
					},
				},
			});
		},
	}),
	mutationCache: new MutationCache({
		onError: (error) => {
			if (isUnauthorizedApiError(error)) {
				return;
			}
		},
	}),
	defaultOptions: {
		queries: {
			staleTime: 60 * 1000,
			// Core has already waited for the Server as long as it makes sense. Asking again on its
			// own would only keep the person waiting before they learn of it.
			retry: (failures, error) =>
				!(error instanceof RuntimeRequestError) && failures < 3,
		},
	},
});

async function getSyncClientIdHeader(): Promise<string | null> {
	if (typeof window === "undefined") {
		return null;
	}

	try {
		return getOrCreateClientId(window.sessionStorage);
	} catch {
		return null;
	}
}

async function getApiClientId(): Promise<string> {
	return (await getSyncClientIdHeader()) ?? crypto.randomUUID();
}

const apiClient = createSessionRefreshingApiClient({
	defaultServerUrl: getServerUrl(),
	getAccountSnapshot: async (originAccountId) => {
		await initializeStorage();
		const accountId = originAccountId ?? (await storage.getActiveAccount());
		if (!accountId) return null;
		const [token, sessionData, serverUrl, account] = await Promise.all([
			storage.getAuthToken(accountId),
			storage.getStoredSessionData(accountId),
			storage.getServerUrl(accountId),
			storage.getAccountMetadata(accountId),
		]);
		return {
			accountId,
			serverUrl: serverUrl ?? getServerUrl(),
			token,
			issuedAt: sessionData?.createdAt ?? null,
			expiresAt: sessionData?.serverExpiresAt ?? sessionData?.expiresAt ?? null,
			insecureTransportConfirmed: account?.insecureTransportConfirmed === true,
		};
	},
	storeRefreshedSession: async (snapshot, { token, sessionId, expiresAt }) => {
		await storage.storeAuthToken(token, snapshot.accountId);
		await storage.updateStoredSessionMetadata(snapshot.accountId, {
			sessionId,
			expiresAt,
		});
	},
	getClientId: getApiClientId,
	clientPlatform: "web",
	clientVersion: import.meta.env.VITE_APP_VERSION ?? "0.0.0",
	onUnauthorized: handleUnauthorizedError,
});

export const getRouter = () => {
	const router = createTanStackRouter({
		routeTree,
		scrollRestoration: true,
		scrollToTopSelectors: ["#auth-scroll-area", "#app-scroll-area"],
		defaultPreloadStaleTime: 0,
		defaultPendingMinMs: 350,
		context: { queryClient },
		defaultPendingComponent: PendingLoader,
		defaultNotFoundComponent: () => <div>Not Found</div>,
		Wrap: ({ children }) => (
			<I18nProvider>
				<QueryClientProvider client={queryClient}>
					<ApiProvider apiClient={apiClient}>
						<RuntimeProvider client={runtimeClient}>
							<StorageAvailabilityBoundary>
								<AccountRuntimeProvider queryClient={queryClient}>
									<TransitionalSyncProvider queryClient={queryClient}>
										<WebPlatformProvider>{children}</WebPlatformProvider>
									</TransitionalSyncProvider>
								</AccountRuntimeProvider>
							</StorageAvailabilityBoundary>
						</RuntimeProvider>
					</ApiProvider>
				</QueryClientProvider>
			</I18nProvider>
		),
	});
	return router;
};

declare module "@tanstack/react-router" {
	interface Register {
		router: ReturnType<typeof getRouter>;
	}
}

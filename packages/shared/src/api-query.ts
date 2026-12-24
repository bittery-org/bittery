import type { ApiClient } from "@bittery/api-contract";

export const apiQueryKeys = {
	meta: ["api", "meta"] as const,
	auth: {
		registrationStatus: ["api", "v1", "auth", "registration-status"] as const,
		me: ["api", "v1", "users", "me"] as const,
	},
	vaults: {
		list: ["api", "v1", "vaults"] as const,
		members: (vaultId: string) =>
			["api", "v1", "vaults", vaultId, "members"] as const,
	},
	items: {
		all: ["api", "v1", "items"] as const,
		get: (itemId: string) => ["api", "v1", "items", itemId] as const,
		inVault: (vaultId: string) =>
			["api", "v1", "vaults", vaultId, "items"] as const,
		trashed: ["api", "v1", "trashed-items"] as const,
		trashedInVault: (vaultId: string) =>
			["api", "v1", "vaults", vaultId, "trashed-items"] as const,
	},
	teams: {
		all: ["api", "v1", "teams"] as const,
		current: ["api", "v1", "teams", "current"] as const,
		pendingInvitations: ["api", "v1", "invitations", "mine"] as const,
	},
	travelMode: ["api", "v1", "travel-mode"] as const,
	shares: {
		list: (itemId: string) =>
			["api", "v1", "items", itemId, "share-links"] as const,
		accessLogs: (linkId: string) =>
			["api", "v1", "share-links", linkId, "access-logs"] as const,
		public: (token: string) =>
			["api", "v1", "public", "share-links", token] as const,
	},
};

/**
 * Query definitions still executed by legacy-client callers: Web's key-material ceremonies
 * (115) and public routes, and Desktop's share list. Runtime-owned reads never use these.
 */
export const apiQueries = {
	meta: (api: ApiClient) => ({
		queryKey: apiQueryKeys.meta,
		queryFn: () => api.meta.get(),
	}),
	auth: {
		registrationStatus: (api: ApiClient) => ({
			queryKey: apiQueryKeys.auth.registrationStatus,
			queryFn: async () => (await api.auth.registrationStatus()).data,
		}),
		me: (api: ApiClient) => ({
			queryKey: apiQueryKeys.auth.me,
			queryFn: async () => (await api.auth.me()).data,
		}),
	},
	vaults: {
		list: (api: ApiClient) => ({
			queryKey: apiQueryKeys.vaults.list,
			queryFn: async () => (await api.vaults.list()).data,
		}),
	},
	shares: {
		list: (api: ApiClient, itemId: string) => ({
			queryKey: apiQueryKeys.shares.list(itemId),
			queryFn: async () => (await api.share.list(itemId)).data,
		}),
		public: (api: ApiClient, token: string) => ({
			queryKey: apiQueryKeys.shares.public(token),
			queryFn: async () => (await api.share.public(token)).data,
		}),
	},
};

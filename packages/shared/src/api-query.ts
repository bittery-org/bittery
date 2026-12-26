import type { ApiClient } from "@bittery/api-contract";

/** What needs no Account, or is about the Team. Everything else comes from the Runtime. */
export const apiQueryKeys = {
	auth: {
		registrationStatus: ["api", "v1", "auth", "registration-status"] as const,
	},
	teams: {
		all: ["api", "v1", "teams"] as const,
		current: ["api", "v1", "teams", "current"] as const,
	},
};

export const apiQueries = {
	meta: (api: ApiClient) => ({
		queryKey: ["api", "meta"] as const,
		queryFn: () => api.meta.get(),
	}),
	shares: {
		public: (api: ApiClient, token: string) => ({
			queryKey: ["api", "v1", "public", "share-links", token] as const,
			queryFn: async () => (await api.share.public(token)).data,
		}),
	},
};

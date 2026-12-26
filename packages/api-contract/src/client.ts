import createClient from "openapi-fetch";
import { parseApiMeta } from "./api-meta.ts";
import { normalizeApiError } from "./errors.ts";
import type { paths } from "./generated/schema.ts";
import {
	type ApiFetch,
	classifyHttpServerUrl,
	type InsecureTransportPolicy,
	reachingServer,
} from "./transport.ts";

export type ApiClientPlatform = "web" | "desktop" | "extension";

export interface ApiClientMetadata {
	id: string;
	platform: ApiClientPlatform;
	version: string;
	/** What the page speaks. Without it the Server hears the language of the browser. */
	language?: string;
}

export interface ApiClientOptions {
	serverUrl: string;
	/** Asked before every request. Plain HTTP to another computer needs both permissions. */
	authorizeInsecureTransport: () => Promise<
		InsecureTransportPolicy | undefined
	>;
	fetch?: ApiFetch;
	getClientMetadata: () => ApiClientMetadata;
}

export type ApiClient = ReturnType<typeof createApiClient>;

async function answered<T>(
	request: Promise<{ data?: T; error?: unknown; response: Response }>,
): Promise<{ data: T }> {
	const { data, error, response } = await request;
	if (!response.ok) throw await normalizeApiError(response, Date.now(), error);
	return { data: data as T };
}

/** The questions of a page that need no Account. Core asks everything else, because it holds the Session. */
export function createApiClient(options: ApiClientOptions) {
	const { url, isRemoteHttp } = classifyHttpServerUrl(options.serverUrl);
	if (url.search || url.hash) {
		throw new TypeError("API base URL must not include a query or fragment.");
	}
	const send = reachingServer(options.fetch ?? ((it) => globalThis.fetch(it)));
	const http = createClient<paths>({
		baseUrl: url.toString().replace(/\/$/, ""),
		async fetch(request) {
			const policy = await options.authorizeInsecureTransport();
			if (
				isRemoteHttp &&
				!(policy?.operatorEnabled && policy.accountConfirmed)
			) {
				throw new TypeError(
					"Remote HTTP requires operator enablement and per-account confirmation.",
				);
			}
			return send(request);
		},
	});
	http.use({
		onRequest({ request }) {
			// Set in place: `new Request(request, ...)` turns the body into a stream, and WebKit cannot
			// upload a streamed request body.
			const { id, platform, version, language } = options.getClientMetadata();
			request.headers.set("Bittery-Client-Id", id);
			request.headers.set("Bittery-Client-Platform", platform);
			request.headers.set("Bittery-Client-Version", version);
			if (language) request.headers.set("Accept-Language", language);
			return request;
		},
	});

	return {
		meta: {
			get: async () =>
				parseApiMeta((await answered(http.GET("/api/meta"))).data),
		},
		door: {
			/** Gives this browser the cookie that opens the Server. */
			async open(secret: string): Promise<void> {
				const headers = { "Bittery-Door": secret };
				await answered(http.POST("/api/v1/door", { headers }));
			},
			/** The whole address. Only somebody who came in already hears it. */
			address: () => answered(http.GET("/api/v1/door")),
		},
		auth: {
			registrationStatus: () =>
				answered(http.GET("/api/v1/auth/registration-status")),
			checkEmail: (body: { email: string }) =>
				answered(http.POST("/api/v1/auth/email-checks", { body })),
		},
		teams: {
			invitations: {
				public: (token: string) =>
					answered(
						http.POST("/api/v1/public/team-invitations/details", {
							body: { token },
						}),
					),
				declinePublic: (token: string) =>
					answered(
						http.POST("/api/v1/public/team-invitations/decline", {
							body: { token },
						}),
					),
			},
		},
		share: {
			public: (token: string) =>
				answered(
					http.GET("/api/v1/public/share-links/{token}", {
						params: { path: { token } },
					}),
				),
			access: (token: string) =>
				answered(
					http.POST("/api/v1/public/share-links/{token}/accesses", {
						params: { path: { token } },
					}),
				),
			emailAccess: (token: string, body: { email: string; code: string }) =>
				answered(
					http.POST("/api/v1/public/share-links/{token}/email-accesses", {
						params: { path: { token } },
						body,
					}),
				),
			verifyEmail: (token: string, body: { email: string }) =>
				answered(
					http.POST("/api/v1/public/share-links/{token}/email-verifications", {
						params: { path: { token } },
						body,
					}),
				),
		},
	};
}

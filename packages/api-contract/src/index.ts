export {
	type ApiClient,
	type ApiClientPlatform,
	createApiClient,
} from "./client.ts";
export {
	ApiError,
	isApiErrorStatus,
	isServerClosed,
	isUnauthorizedApiError,
} from "./errors.ts";
export type { ItemCategory, VaultRole } from "./facade-types.ts";
export {
	type ApiFetch,
	ApiTransportError,
	classifyHttpServerUrl,
	type InsecureTransportPolicy,
	isApiTransportError,
} from "./transport.ts";

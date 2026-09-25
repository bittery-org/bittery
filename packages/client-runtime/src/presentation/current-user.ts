import type { RuntimeClient, RuntimeCurrentUser } from "../client";
import { serverReadKey } from "./server-read";

/** The Server read resource behind the signed-in User's Server-only fields. */
export const CURRENT_USER_RESOURCE = "currentUser";

export function readCurrentUser(
	runtime: RuntimeClient,
	accountId: string,
	signal: AbortSignal,
): Promise<RuntimeCurrentUser> {
	return runtime.readCurrentUser({ accountId }, { signal });
}

/**
 * The same read as a query a route guard can ensure, sharing the hook's cache entry. An
 * unreachable Server rejects with `CONNECTION_REQUIRED`; a guard never assumes a role.
 */
export function currentUserQuery(runtime: RuntimeClient, accountId: string) {
	return {
		queryKey: serverReadKey(CURRENT_USER_RESOURCE, accountId),
		queryFn: ({ signal }: { signal: AbortSignal }) =>
			readCurrentUser(runtime, accountId, signal),
	};
}

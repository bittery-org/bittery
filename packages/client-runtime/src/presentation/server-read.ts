import { RuntimeRequestError } from "../client";

/**
 * The presentation of one online-only, Account-scoped Server read. `offline` means the
 * Server could not be reached (`CONNECTION_REQUIRED`); it is distinct from a `failed` answer
 * and from an absent resource, which the read's own data expresses. A gated feature whose
 * read is not `ready` is unavailable, never assumed allowed or denied.
 */
export type ServerReadState<T> =
	| { status: "locked" }
	| { status: "loading" }
	| { status: "ready"; data: T }
	| { status: "offline" }
	| { status: "failed"; error: unknown };

export function isConnectionRequired(error: unknown): boolean {
	return (
		error instanceof RuntimeRequestError && error.code === "CONNECTION_REQUIRED"
	);
}

export function deriveServerReadState<T>(read: {
	accountId: string | null | undefined;
	data: T | undefined;
	error: unknown;
}): ServerReadState<T> {
	if (!read.accountId) return { status: "locked" };
	// The latest attempt wins: earlier data is not served once a refetch failed.
	if (read.error != null)
		return isConnectionRequired(read.error)
			? { status: "offline" }
			: { status: "failed", error: read.error };
	if (read.data !== undefined) return { status: "ready", data: read.data };
	return { status: "loading" };
}

/**
 * Query-key prefix for one Server read resource. Hosts invalidate a resource with
 * `serverReadKey(resource)`; the Account id is the next key segment.
 */
export function serverReadKey(resource: string, accountId?: string | null) {
	return accountId === undefined
		? (["runtime-server-read", resource] as const)
		: (["runtime-server-read", resource, accountId] as const);
}

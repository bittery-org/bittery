import { type RuntimeClient, RuntimeRequestError } from "../client";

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
 * `serverReadKey(resource)`; the Account id is the next key segment, and a parameterised
 * read (a member, audit filters) appends its typed variables last.
 */
export function serverReadKey(
	resource: string,
	accountId?: string | null,
	variables?: unknown,
) {
	if (accountId === undefined)
		return ["runtime-server-read", resource] as const;
	return variables === undefined
		? (["runtime-server-read", resource, accountId] as const)
		: (["runtime-server-read", resource, accountId, variables] as const);
}

/**
 * The one query definition for a Server read, shared by its hook and by route guards so
 * both use the same cache entry and policy. `networkMode: "always"`: Core, not the
 * browser's online flag, decides reachability, so an offline read settles as
 * `CONNECTION_REQUIRED` instead of pausing (which would leave a hook loading forever and
 * a guard's navigation hanging). An unreachable Server is never retried in a loop.
 */
export function serverReadQuery<T>(
	resource: string,
	runtime: RuntimeClient,
	accountId: string,
	read: (
		runtime: RuntimeClient,
		accountId: string,
		signal: AbortSignal,
	) => Promise<T>,
	variables?: unknown,
) {
	return {
		queryKey: serverReadKey(resource, accountId, variables),
		queryFn: ({ signal }: { signal: AbortSignal }) =>
			read(runtime, accountId, signal),
		retry: (failures: number, error: unknown) =>
			!isConnectionRequired(error) && failures < 1,
		networkMode: "always" as const,
	};
}

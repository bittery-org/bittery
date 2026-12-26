import { type QueryKey, useQuery } from "@tanstack/react-query";
import type { RuntimeClient } from "../../client";
import {
	deriveServerReadState,
	type ServerReadState,
	serverReadKey,
	serverReadQuery,
} from "../../presentation/server-read";
import { useRuntimeClient } from "../context";
import { useRuntimeSession } from "../hooks";

/**
 * `variables` are the read's typed inputs (a member id, audit filters): part of the cache key
 * and captured by `read`. `enabled: false` holds a read whose input is not chosen yet; it
 * stays `loading`. `extendsPrevious` says for which variables before the last answer stays while the new
 * ones are read (so "Load more" extends a list instead of blanking it) - but only an answer of the
 * same Account, never another Account's, even for a moment. `rereadOnOpen` asks the Server every
 * time a screen shows the read, however fresh the host's cache considers the last answer.
 * `isDecrypted` says that the answer holds what only an open Vault may show, so the cache drops it
 * as soon as no screen shows it. `showsOwnError` says that every screen of this read shows a failure
 * itself, so the host does not announce it as well.
 */
export interface ServerReadOptions {
	variables?: unknown;
	enabled?: boolean;
	extendsPrevious?: (before: unknown) => boolean;
	rereadOnOpen?: boolean;
	isDecrypted?: boolean;
	showsOwnError?: boolean;
}

/** Whether a newer attempt of the read is in flight, e.g. behind a kept previous answer. */
export type ServerReadResult<T> = ServerReadState<T> & { fetching: boolean };

/**
 * The one binding every closed online-only Server read goes through. Each resource gets one
 * hook built on this, shared by all of its callers. Data is served only while the Account is
 * unlocked; an unreachable Server is `offline`, never retried in a loop, and refetched when
 * the host reconnects.
 */
export function useRuntimeServerRead<T>(
	resource: string,
	read: (
		runtime: RuntimeClient,
		accountId: string,
		signal: AbortSignal,
	) => Promise<T>,
	options: ServerReadOptions = {},
): ServerReadResult<T> {
	const runtime = useRuntimeClient();
	const session = useRuntimeSession();
	const accountId = session.state === "unlocked" ? session.accountId : null;
	const definition = accountId
		? serverReadQuery(resource, runtime, accountId, read, options.variables)
		: null;
	const query = useQuery<T, Error, T, QueryKey>({
		queryKey: definition?.queryKey ?? serverReadKey(resource, null),
		queryFn:
			definition?.queryFn ??
			(() => Promise.reject(new Error("No unlocked Account"))),
		retry: definition?.retry ?? false,
		networkMode: "always",
		enabled: definition !== null && (options.enabled ?? true),
		refetchOnMount: options.rereadOnOpen ? "always" : true,
		...(options.isDecrypted && { gcTime: 0 }),
		meta: { showsOwnError: options.showsOwnError ?? false },
		// The Account id is the key's third segment: a kept answer never crosses Accounts.
		placeholderData: (previous, before) =>
			before?.queryKey[2] === accountId &&
			options.extendsPrevious?.(before.queryKey[3])
				? previous
				: undefined,
	});
	return {
		...deriveServerReadState({
			accountId,
			data: query.data,
			error: query.error,
		}),
		fetching: query.isFetching,
	};
}

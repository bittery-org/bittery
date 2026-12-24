import { RuntimeRequestError } from "@bittery/client-runtime/client";
import {
	deriveServerReadState,
	type ServerReadState,
	type serverReadQuery,
} from "@bittery/client-runtime/presentation";
import type { QueryClient } from "@tanstack/react-query";
import { redirect } from "@tanstack/react-router";

/**
 * A route guard's view of one Server read, derived exactly as the hook derives it: the
 * latest attempt wins. A read whose latest attempt failed is fetched again rather than
 * served from cache, so a guard's retry recovers once the Server answers.
 */
export async function settleServerRead<T>(
	queryClient: QueryClient,
	query: ReturnType<typeof serverReadQuery<T>>,
	accountId: string,
): Promise<ServerReadState<T>> {
	const failed = queryClient.getQueryState(query.queryKey)?.error != null;
	try {
		await (failed
			? queryClient.fetchQuery(query)
			: queryClient.ensureQueryData(query));
	} catch {
		// The failure is the query's latest attempt; its state carries it.
	}
	const state = queryClient.getQueryState<T>(query.queryKey);
	return deriveServerReadState({
		accountId,
		data: state?.data,
		error: state?.error,
	});
}

/**
 * A guard's decision on a read that must be `ready`. Anything else rejects the navigation
 * the same way for every Server-read guard: a locked Account goes home, and the Runtime's
 * error reaches `ServerReadRouteError`, which renders `CONNECTION_REQUIRED` as offline and
 * anything else as failed. No outcome is ever assumed allowed or denied.
 */
export function requireServerRead<T>(read: ServerReadState<T>): T {
	switch (read.status) {
		case "ready":
			return read.data;
		case "locked":
			throw redirect({ to: "/vaults" });
		case "offline":
			throw new RuntimeRequestError(
				"CONNECTION_REQUIRED",
				"A Server read needs a connection to the Server",
			);
		case "failed":
			throw read.error;
		case "loading":
			throw new RuntimeRequestError(
				"RETRYABLE_TRANSPORT",
				"A Server read did not settle",
			);
	}
}

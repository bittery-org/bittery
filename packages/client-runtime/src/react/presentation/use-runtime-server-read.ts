import { useQuery } from "@tanstack/react-query";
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
): ServerReadState<T> {
	const runtime = useRuntimeClient();
	const session = useRuntimeSession();
	const accountId = session.state === "unlocked" ? session.accountId : null;
	const query = useQuery(
		accountId
			? serverReadQuery(resource, runtime, accountId, read)
			: {
					queryKey: serverReadKey(resource, null),
					queryFn: (): Promise<T> =>
						Promise.reject(new Error("No unlocked Account")),
					enabled: false,
				},
	);
	return deriveServerReadState({
		accountId,
		data: query.data,
		error: query.error,
	});
}

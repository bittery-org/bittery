import {
	onlineManager,
	type QueryClient,
	type QueryKey,
	useQueryClient,
} from "@tanstack/react-query";
import { useCallback, useRef, useState } from "react";
import type { RuntimeClient } from "../../client";
import { isConnectionRequired } from "../../presentation/server-read";
import { useRuntimeClient } from "../context";
import { useRuntimeSession } from "../hooks";
import { useRuntimeMutation } from "./use-runtime-mutation";

export interface RuntimeServerCommandOptions<Input, Output> {
	/** Sends the closed Runtime command for the unlocked Account. */
	send: (
		runtime: RuntimeClient,
		accountId: string,
		input: Input,
		signal: AbortSignal,
	) => Promise<Output>;
	/** Query keys (or prefixes) whose reads the answered command may have made stale. */
	invalidates: (input: Input) => readonly QueryKey[];
	/** Marks a command pending per row, e.g. per Session id; see `isPendingFor`. */
	pendingKey?: (input: Input) => string;
	/**
	 * After `CONNECTION_REQUIRED`, invalidate once the host reports it is online again. For a
	 * command whose reply may have been lost after the Server applied it (a Team deletion),
	 * nothing can be re-read offline; the next online moment re-reads it instead.
	 */
	invalidateAfterReconnect?: boolean;
}

function invalidateAll(queryClient: QueryClient, keys: readonly QueryKey[]) {
	for (const queryKey of keys) void queryClient.invalidateQueries({ queryKey });
}

/**
 * One online-only Runtime command with post-answer invalidation. Nothing is queued: offline
 * is a `CONNECTION_REQUIRED` failure. Every other answered outcome - success, a refusal, a
 * missing resource or a typed problem - invalidates `invalidates(input)`, because the
 * caller's copy may be stale. An offline answer does not: nothing new is known, and
 * reconnecting refetches anyway. Invalidation is never awaited, so a slow or failing
 * refetch never holds the command's answer.
 */
export function useRuntimeServerCommand<Input, Output>(
	options: RuntimeServerCommandOptions<Input, Output>,
) {
	const runtime = useRuntimeClient();
	const queryClient = useQueryClient();
	const session = useRuntimeSession();
	const accountId = session.state === "unlocked" ? session.accountId : null;
	const [pending, setPending] = useState<ReadonlySet<string>>(() => new Set());
	// The latest options, so inline callbacks never recreate the command.
	const latest = useRef(options);
	latest.current = options;

	const owner = useCallback(() => accountId, [accountId]);
	const mutationFn = useCallback(
		async (input: Input, signal: AbortSignal): Promise<Output> => {
			const { send, invalidates, pendingKey, invalidateAfterReconnect } =
				latest.current;
			const key = pendingKey?.(input);
			if (key !== undefined)
				setPending((current) => new Set(current).add(key));
			let offline = false;
			try {
				if (!accountId) throw new Error("No unlocked Account");
				return await send(runtime, accountId, input, signal);
			} catch (error) {
				offline = isConnectionRequired(error);
				throw error;
			} finally {
				if (key !== undefined)
					setPending((current) => {
						const next = new Set(current);
						next.delete(key);
						return next;
					});
				const keys = invalidates(input);
				if (!offline) invalidateAll(queryClient, keys);
				else if (invalidateAfterReconnect) {
					const release = onlineManager.subscribe((online) => {
						if (!online) return;
						release();
						invalidateAll(queryClient, keys);
					});
				}
			}
		},
		[runtime, queryClient, accountId],
	);
	const mutation = useRuntimeMutation<Input, Output>({
		accountId: owner,
		mutationFn,
	});
	return {
		...mutation,
		isPendingFor: (key: string) => pending.has(key),
	};
}

import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import type {
	RuntimeDeviceSessionRename,
	RuntimeDeviceSessionRevoke,
	RuntimeDeviceSessions,
} from "../../client";
import {
	isConnectionRequired,
	type ServerReadState,
	serverReadKey,
} from "../../presentation/server-read";
import { useRuntimeClient } from "../context";
import { useRuntimeSession } from "../hooks";
import { useRuntimeMutation } from "./use-runtime-mutation";
import { useRuntimeServerRead } from "./use-runtime-server-read";

/** The Server read resource behind every Device Session caller. */
export const DEVICE_SESSIONS_RESOURCE = "deviceSessions";

/**
 * This Account's signed-in Sessions. Online-only: an unreachable Server is `offline`,
 * never an empty list.
 */
export function useRuntimeDeviceSessions(): ServerReadState<RuntimeDeviceSessions> {
	return useRuntimeServerRead(
		DEVICE_SESSIONS_RESOURCE,
		(runtime, accountId, signal) =>
			runtime.readDeviceSessions({ accountId }, { signal }),
	);
}

/**
 * The online-only Session commands for the unlocked Account. Nothing is queued: offline is
 * a `CONNECTION_REQUIRED` failure. Every other settled command re-reads the list — success,
 * a refusal, a missing Session or a typed problem all mean the caller's copy may be stale.
 * An offline command does not: nothing new is known, and reconnecting refetches anyway.
 * `isPending` is per Session, so only the row acted on shows a pending command.
 */
export function useRuntimeDeviceSessionCommands() {
	const runtime = useRuntimeClient();
	const queryClient = useQueryClient();
	const session = useRuntimeSession();
	const accountId = session.state === "unlocked" ? session.accountId : null;
	const [pending, setPending] = useState<ReadonlySet<string>>(() => new Set());

	async function settle<T>(sessionId: string, command: () => Promise<T>) {
		setPending((current) => new Set(current).add(sessionId));
		let offline = false;
		try {
			return await command();
		} catch (error) {
			offline = isConnectionRequired(error);
			throw error;
		} finally {
			setPending((current) => {
				const next = new Set(current);
				next.delete(sessionId);
				return next;
			});
			// Not awaited: a slow or failing refetch never holds the command's answer.
			if (!offline)
				void queryClient.invalidateQueries({
					queryKey: serverReadKey(DEVICE_SESSIONS_RESOURCE),
				});
		}
	}

	const rename = useRuntimeMutation<
		{ sessionId: string; deviceName: string },
		RuntimeDeviceSessionRename
	>({
		accountId: () => accountId,
		mutationFn: (input, signal) =>
			settle(input.sessionId, () => {
				if (!accountId) throw new Error("No unlocked Account");
				return runtime.renameDeviceSession(
					{ accountId, ...input },
					{ signal },
				);
			}),
	});
	const revoke = useRuntimeMutation<
		{ sessionId: string },
		RuntimeDeviceSessionRevoke
	>({
		accountId: () => accountId,
		mutationFn: (input, signal) =>
			settle(input.sessionId, () => {
				if (!accountId) throw new Error("No unlocked Account");
				return runtime.revokeDeviceSession(
					{ accountId, ...input },
					{ signal },
				);
			}),
	});
	return {
		rename,
		revoke,
		isPending: (sessionId: string) => pending.has(sessionId),
	};
}

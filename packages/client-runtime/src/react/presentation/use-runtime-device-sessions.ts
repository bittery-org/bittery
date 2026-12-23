import type {
	RuntimeDeviceSessionRename,
	RuntimeDeviceSessionRevoke,
	RuntimeDeviceSessions,
} from "../../client";
import {
	type ServerReadState,
	serverReadKey,
} from "../../presentation/server-read";
import { useRuntimeServerCommand } from "./use-runtime-server-command";
import { useRuntimeServerRead } from "./use-runtime-server-read";

/** The Server read resource behind every Device Session caller. */
export const DEVICE_SESSIONS_RESOURCE = "deviceSessions";

/**
 * This Account's signed-in Sessions. Online-only: an unreachable Server is `offline`,
 * never an empty list and never an old one, because other Devices change it.
 */
export function useRuntimeDeviceSessions(): ServerReadState<RuntimeDeviceSessions> {
	return useRuntimeServerRead(
		DEVICE_SESSIONS_RESOURCE,
		(runtime, accountId, signal) =>
			runtime.readDeviceSessions({ accountId }, { signal }),
		{ rereadOnOpen: true },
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
	const invalidates = () => [serverReadKey(DEVICE_SESSIONS_RESOURCE)];
	const pendingKey = (input: { sessionId: string }) => input.sessionId;
	const rename = useRuntimeServerCommand<
		{ sessionId: string; deviceName: string },
		RuntimeDeviceSessionRename
	>({
		send: (runtime, accountId, input, signal) =>
			runtime.renameDeviceSession({ accountId, ...input }, { signal }),
		invalidates,
		pendingKey,
	});
	const revoke = useRuntimeServerCommand<
		{ sessionId: string },
		RuntimeDeviceSessionRevoke
	>({
		send: (runtime, accountId, input, signal) =>
			runtime.revokeDeviceSession({ accountId, ...input }, { signal }),
		invalidates,
		pendingKey,
	});
	return {
		rename,
		revoke,
		isPending: (sessionId: string) =>
			rename.isPendingFor(sessionId) || revoke.isPendingFor(sessionId),
	};
}

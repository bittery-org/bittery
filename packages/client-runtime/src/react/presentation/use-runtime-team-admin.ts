import { hashKey, type QueryKey } from "@tanstack/react-query";
import type {
	RuntimeAuditLog,
	RuntimeAuditLogQuery,
	RuntimeClient,
	RuntimeMemberRemoval,
	RuntimeServerAddress,
	RuntimeTeamAdmin,
	RuntimeTeamMemberAccess,
	RuntimeTeamUpdated,
	RuntimeVaultMemberRoleUpdated,
} from "../../client";
import type { ServerReadState } from "../../presentation/server-read";
import { serverReadKey } from "../../presentation/server-read";
import {
	readAuditLog,
	readTeamAdmin,
	readTeamMemberAccess,
	TEAM_ADMIN_SERVER_READS,
	teamAdminServerReadKeys,
} from "../../presentation/team-admin";
import { useShownVaultIds } from "../hooks";
import { useRuntimeServerCommand } from "./use-runtime-server-command";
import {
	type ServerReadResult,
	useRuntimeServerRead,
} from "./use-runtime-server-read";

/**
 * The current Team and its members, with the Vaults that each of them waits for (`waitingVaults`).
 * Online-only. Nothing tells a device that somebody joined, so it asks again when a screen opens. It
 * names Vaults, so another set of them, for example with Travel mode, needs another answer.
 */
export function useRuntimeTeamAdmin(): ServerReadState<RuntimeTeamAdmin> {
	const vaultIds = useShownVaultIds();
	return useRuntimeServerRead(TEAM_ADMIN_SERVER_READS.team, readTeamAdmin, {
		variables: vaultIds,
		enabled: vaultIds !== null,
		rereadOnOpen: true,
		isDecrypted: true,
	});
}

/**
 * One member's access inventory. `null` reads nothing and stays `loading` until a member is
 * chosen. Online-only.
 */
export function useRuntimeTeamMemberAccess(
	userId: string | null,
): ServerReadState<RuntimeTeamMemberAccess> {
	return useRuntimeServerRead(
		TEAM_ADMIN_SERVER_READS.memberAccess,
		readTeamMemberAccess(userId ?? ""),
		{ variables: userId, enabled: userId !== null },
	);
}

/**
 * The newest audit events for typed filters; Core owns the Server's cursors. A larger count keeps the
 * previous answer on screen while `fetching`, so "Load more" extends the list instead of blanking it.
 * Another filter does not, because the events before would stand below it.
 */
export function useRuntimeAuditLog(
	query: RuntimeAuditLogQuery,
): ServerReadResult<RuntimeAuditLog> {
	return useRuntimeServerRead(
		TEAM_ADMIN_SERVER_READS.auditLog,
		readAuditLog(query),
		{
			variables: query,
			extendsPrevious: (before) =>
				hashKey([{ ...Object(before), limit: query.limit }]) ===
				hashKey([query]),
		},
	);
}

type CommandInput<Name extends keyof RuntimeClient> = Omit<
	Parameters<RuntimeClient[Name]>[0],
	"accountId"
>;

/**
 * Renames the current Team. Online-only; offline rejects with `CONNECTION_REQUIRED`.
 * `hostKeys` are the host's own reads of the Team (e.g. its Team page), refreshed with the
 * Team administration reads after every answered outcome.
 */
export function useRuntimeUpdateTeam(hostKeys: readonly QueryKey[] = []) {
	return useRuntimeServerCommand<
		CommandInput<"updateTeam">,
		RuntimeTeamUpdated
	>({
		send: (runtime, accountId, input, signal) =>
			runtime.updateTeam({ accountId, ...input }, { signal }),
		invalidates: () => [...teamAdminServerReadKeys(), ...hostKeys],
	});
}

/** Sets the current Team's picture, or removes it with `file: null`. Online-only. */
export function useRuntimeSetTeamImage(hostKeys: readonly QueryKey[] = []) {
	return useRuntimeServerCommand<CommandInput<"setTeamImage">, void>({
		send: (runtime, accountId, input, signal) =>
			runtime.setTeamImage({ accountId, ...input }, { signal }),
		invalidates: () => [...teamAdminServerReadKeys(), ...hostKeys],
	});
}

/** Makes a Member an admin of the Team, or an admin a Member. Online-only. */
export function useRuntimeUpdateTeamMemberRole(
	hostKeys: readonly QueryKey[] = [],
) {
	return useRuntimeServerCommand<CommandInput<"updateTeamMemberRole">, void>({
		send: (runtime, accountId, input, signal) =>
			runtime.updateTeamMemberRole({ accountId, ...input }, { signal }),
		invalidates: () => [...teamAdminServerReadKeys(), ...hostKeys],
		pendingKey: ({ userId }) => userId,
	});
}

/** Changes one Vault member's role. Online-only; their access changes through Sync. */
export function useRuntimeUpdateVaultMemberRole(
	hostKeys: readonly QueryKey[] = [],
) {
	return useRuntimeServerCommand<
		CommandInput<"updateVaultMemberRole">,
		RuntimeVaultMemberRoleUpdated
	>({
		send: (runtime, accountId, input, signal) =>
			runtime.updateVaultMemberRole({ accountId, ...input }, { signal }),
		invalidates: () => [...teamAdminServerReadKeys(), ...hostKeys],
	});
}

/**
 * Removes one Team member. Access ends at once; Core then replaces the keys of the shared
 * Vaults this Account manages and names those that still need one. Online-only.
 */
export function useRuntimeRemoveTeamMember(hostKeys: readonly QueryKey[] = []) {
	return useRuntimeServerCommand<
		CommandInput<"removeTeamMember">,
		RuntimeMemberRemoval
	>({
		send: (runtime, accountId, input, signal) =>
			runtime.removeTeamMember({ accountId, ...input }, { signal }),
		invalidates: () => [...teamAdminServerReadKeys(), ...hostKeys],
		pendingKey: ({ userId }) => userId,
		invalidateAfterReconnect: true,
	});
}

/** Removes one Vault member, with the same two steps as a removal from the Team. */
export function useRuntimeRemoveVaultMember(
	hostKeys: readonly QueryKey[] = [],
) {
	return useRuntimeServerCommand<
		CommandInput<"removeVaultMember">,
		RuntimeMemberRemoval
	>({
		send: (runtime, accountId, input, signal) =>
			runtime.removeVaultMember({ accountId, ...input }, { signal }),
		invalidates: () => [...teamAdminServerReadKeys(), ...hostKeys],
		pendingKey: ({ userId }) => userId,
		invalidateAfterReconnect: true,
	});
}

export function useRuntimeBackupStatus() {
	return useRuntimeServerRead(
		"backups",
		(runtime, accountId, signal) =>
			runtime.readBackupStatus(accountId, { signal }),
		{ rereadOnOpen: true, showsOwnError: true },
	);
}

const SERVER_ADDRESS = "serverAddress";

/** The whole address of the Server, with its secret part, and whether share links open without it. */
export function useRuntimeServerAddress(): ServerReadState<RuntimeServerAddress> {
	return useRuntimeServerRead(
		SERVER_ADDRESS,
		(runtime, accountId, signal) =>
			runtime.readServerAddress(accountId, { signal }),
		{ isDecrypted: true, showsOwnError: true },
	);
}

/** Opens or closes share links for people without the whole address. */
export function useRuntimeSetShareLinksOpen() {
	return useRuntimeServerCommand<boolean, void>({
		send: (runtime, accountId, open, signal) =>
			runtime.setShareLinksOpen({ accountId, open }, { signal }),
		invalidates: () => [serverReadKey(SERVER_ADDRESS)],
	});
}

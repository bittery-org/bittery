import type { QueryKey } from "@tanstack/react-query";
import type { GivenAccess, KeyWords, RuntimeClient } from "../../client";
import type { ServerReadState } from "../../presentation/server-read";
import { teamAdminServerReadKeys } from "../../presentation/team-admin";
import { useRuntimeServerCommand } from "./use-runtime-server-command";
import { useRuntimeServerRead } from "./use-runtime-server-read";

type CommandInput<Name extends keyof RuntimeClient> = Omit<
	Parameters<RuntimeClient[Name]>[0],
	"accountId"
>;

/**
 * Gives every person every Vault. The answer names each pair, and the same input can be sent again for
 * those that were refused. The `waitingVaults` of a Member can be passed as they are.
 */
export function useRuntimeGiveAccess(hostKeys: readonly QueryKey[] = []) {
	return useRuntimeServerCommand<
		CommandInput<"giveAccess">,
		readonly GivenAccess[]
	>({
		send: (runtime, accountId, input, signal) =>
			runtime.giveAccess({ accountId, ...input }, { signal }),
		invalidates: () => [...teamAdminServerReadKeys(), ...hostKeys],
		invalidateAfterReconnect: true,
	});
}

/** Somebody does not get a Vault that they wait for. */
export function useRuntimeDismissWaitingVault(
	hostKeys: readonly QueryKey[] = [],
) {
	return useRuntimeServerCommand<CommandInput<"dismissWaitingVault">, void>({
		send: (runtime, accountId, input, signal) =>
			runtime.dismissWaitingVault({ accountId, ...input }, { signal }),
		invalidates: () => [...teamAdminServerReadKeys(), ...hostKeys],
	});
}

/**
 * The eight words of a person, or without a User the own ones. They are only shown: nothing has to be
 * confirmed. Asking for the words of a person needs a connection the first time.
 */
export function useRuntimeKeyWords(
	userId: string | null = null,
): ServerReadState<KeyWords> {
	return useRuntimeServerRead(
		"keyWords",
		(runtime, accountId, signal) =>
			runtime.readKeyWords({ accountId, userId }, { signal }),
		{ variables: userId },
	);
}

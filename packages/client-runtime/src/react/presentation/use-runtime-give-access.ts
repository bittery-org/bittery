import type { QueryKey } from "@tanstack/react-query";
import type {
	GivenAccess,
	KeyWords,
	RuntimeClient,
	WaitingPerson,
} from "../../client";
import {
	type ServerReadState,
	serverReadKey,
} from "../../presentation/server-read";
import { teamAdminServerReadKeys } from "../../presentation/team-admin";
import { useRuntimeItemsView } from "./use-runtime-items-view";
import { useRuntimeServerCommand } from "./use-runtime-server-command";
import { useRuntimeServerRead } from "./use-runtime-server-read";

/** The Server read resource behind "Karla is here, and 3 Vaults wait". */
export const WAITING_PEOPLE_RESOURCE = "waitingPeople";

type CommandInput<Name extends keyof RuntimeClient> = Omit<
	Parameters<RuntimeClient[Name]>[0],
	"accountId"
>;

/**
 * Everybody who joined and waits for Vaults that this User manages, with the names of these Vaults.
 * Online-only. Nothing tells a device that somebody joined, so it asks again when a screen opens.
 */
export function useRuntimeWaitingPeople(): ServerReadState<
	readonly WaitingPerson[]
> {
	const { state, vaults } = useRuntimeItemsView();
	return useRuntimeServerRead(
		WAITING_PEOPLE_RESOURCE,
		(runtime, accountId, signal) =>
			runtime.listWaitingPeople({ accountId }, { signal }),
		{
			variables: vaults.map((vault) => vault.id),
			enabled: state === "ready",
			rereadOnOpen: true,
			isDecrypted: true,
		},
	);
}

/**
 * Gives every person every Vault. The answer names each pair, and the same input can be sent again for
 * those that were refused. A waiting person's `vaults` can be passed as they are.
 */
export function useRuntimeGiveAccess(hostKeys: readonly QueryKey[] = []) {
	return useRuntimeServerCommand<
		CommandInput<"giveAccess">,
		readonly GivenAccess[]
	>({
		send: (runtime, accountId, input, signal) =>
			runtime.giveAccess({ accountId, ...input }, { signal }),
		invalidates: () => [
			serverReadKey(WAITING_PEOPLE_RESOURCE),
			...teamAdminServerReadKeys(),
			...hostKeys,
		],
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
		invalidates: () => [
			serverReadKey(WAITING_PEOPLE_RESOURCE),
			...teamAdminServerReadKeys(),
			...hostKeys,
		],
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

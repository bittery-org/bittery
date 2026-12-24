import type { RuntimeOwnShareLinks } from "../../client";
import {
	type ServerReadState,
	serverReadKey,
} from "../../presentation/server-read";
import { useRuntimeItemsView } from "./use-runtime-items-view";
import { useRuntimeServerCommand } from "./use-runtime-server-command";
import { useRuntimeServerRead } from "./use-runtime-server-read";

/** The Server read resource behind the page with all links of this person. */
export const OWN_SHARE_LINKS_RESOURCE = "ownShareLinks";

/**
 * The open share links of this person over all Vaults, the newest first. Online-only: an unreachable
 * Server is `offline`, never an empty list. When a Vault comes or goes, for example with Travel mode,
 * the list is asked for again and the earlier one is gone.
 */
export function useRuntimeOwnShareLinks(): ServerReadState<RuntimeOwnShareLinks> {
	const { state, vaults } = useRuntimeItemsView();
	return useRuntimeServerRead(
		OWN_SHARE_LINKS_RESOURCE,
		(runtime, accountId, signal) =>
			runtime.listOwnShareLinks({ accountId }, { signal }),
		{
			variables: vaults.map((vault) => vault.id),
			enabled: state === "ready",
			rereadOnOpen: true,
			isDecrypted: true,
			showsOwnError: true,
		},
	);
}

/** Ends one link. `isPendingFor(linkId)` says which row waits. */
export function useRuntimeRevokeShareLink() {
	return useRuntimeServerCommand({
		send: (
			runtime,
			accountId,
			input: { itemId: string; linkId: string },
			signal,
		) => runtime.revokeShareLink({ accountId, ...input }, { signal }),
		invalidates: () => [serverReadKey(OWN_SHARE_LINKS_RESOURCE)],
		pendingKey: (input) => input.linkId,
	});
}

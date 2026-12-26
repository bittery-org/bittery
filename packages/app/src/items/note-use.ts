import type { RuntimeClient } from "@bittery/client-runtime/client";
import type { RuntimeVaultOption } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useEffect } from "react";
import type { Item } from "./items-provider";

/** Nobody waits for it. If this Device cannot remember it, only the order is another one. */
const forget = () => {};

/** Remembers that somebody has used an Item: they copied something from it or opened its website. */
export const noteItemUsed = (
	runtime: RuntimeClient,
	{ accountId, id }: Pick<Item, "accountId" | "id">,
): void => void runtime.noteItemUsed(accountId, id).catch(forget);

/** Remembers that somebody has opened a Vault. */
export function useNoteVaultOpened(vault: RuntimeVaultOption | undefined) {
	const runtime = useRuntimeClient();
	const { accountId, id } = vault ?? {};
	useEffect(() => {
		if (accountId && id) runtime.noteVaultOpened(accountId, id).catch(forget);
	}, [runtime, accountId, id]);
}

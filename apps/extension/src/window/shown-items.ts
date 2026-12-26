import type { RuntimeClient } from "@bittery/client-runtime/client";
import type { ItemsProjection } from "@bittery/client-runtime/protocol";
import { useEffect, useState } from "react";
import { faceOf, ready } from "@/runtime/store";

/** What these open Accounts show. A question names an entry or a Vault only by its id, and somebody wants to see it. */
export function useShownItems(
	client: Pick<RuntimeClient, "items">,
	accountIds: readonly string[],
) {
	const [shown, setShown] = useState<Record<string, ItemsProjection>>({});
	const all = accountIds.join(" ");
	useEffect(() => {
		let isCurrent = true;
		for (const accountId of all.split(" ").filter(Boolean))
			void ready(client.items(accountId), (it) =>
				it.state === "ready" ? it.value : undefined,
			).then((items) => {
				if (isCurrent) setShown((now) => ({ ...now, [accountId]: items }));
			});
		return () => {
			isCurrent = false;
		};
	}, [client, all]);
	return {
		vaultOf: (it: { accountId: string; vaultId: string }) =>
			faceOf(
				shown[it.accountId]?.vaults.find(
					({ vaultId }) => vaultId === it.vaultId,
				),
			),
		/** The address that a login was saved for. */
		addressOf: (it: { accountId: string; itemId?: string | null }) => {
			const data = shown[it.accountId]?.items.find(
				({ itemId }) => itemId === it.itemId,
			)?.data;
			return data?.category === "login" ? (data.data.url ?? null) : null;
		},
	};
}

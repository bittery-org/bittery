import type { RuntimeClient } from "@bittery/client-runtime/client";
import type { ItemsProjection } from "@bittery/client-runtime/protocol";
import { useEffect, useState } from "react";
import { faceOf } from "@/runtime/store";

/** What these open Accounts show. A question names an entry or a Vault only by its id, and somebody wants to see it. */
export function useShownItems(
	client: Pick<RuntimeClient, "items">,
	accountIds: readonly string[],
) {
	const [shown, setShown] = useState<Record<string, ItemsProjection>>({});
	const all = accountIds.join(" ");
	useEffect(() => {
		const stops = all
			.split(" ")
			.filter(Boolean)
			.map((accountId) => {
				const store = client.items(accountId);
				const take = () => {
					const it = store.getSnapshot();
					if (it.state === "ready")
						setShown((now) => ({ ...now, [accountId]: it.value }));
				};
				const stop = store.subscribe(take);
				take();
				return stop;
			});
		return () => {
			for (const stop of stops) stop();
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

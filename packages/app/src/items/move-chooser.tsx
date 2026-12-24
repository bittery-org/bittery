import { creatableVaults } from "@bittery/client-runtime/presentation";
import {
	useRuntimeSession,
	useRuntimeWritableVaults,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Chooser } from "@bittery/ui";
import type { RefObject } from "react";
import { labelOf } from "../account/other-accounts";
import { MOST_RECENT, useVaultChoices, VaultSign } from "../vaults/vault-look";
import { type TargetElsewhere, useItemActions } from "./item-actions";
import { type Item, useItems } from "./items-provider";

/** The Vault that an Item goes to. It goes at once, because it can come back. */
export function MoveChooser({
	item,
	isOpen,
	onChange,
	at,
}: {
	item: Item;
	isOpen: boolean;
	onChange: (isOpen: boolean) => void;
	at: RefObject<HTMLElement | null>;
}) {
	const { m } = useI18n();
	const { sortedVaults, recentVaultIds, vaultById } = useItems();
	const { move, moveToAccount } = useItemActions();
	const elsewhere = useVaultsElsewhere(item.accountId, isOpen);
	return (
		<Chooser
			title={m.item_move_title()}
			ask={m.vault_find()}
			options={[
				...useVaultChoices(creatableVaults(sortedVaults)),
				...elsewhere.map((vault) => ({
					value: vault.vaultId,
					label: vault.name,
					sign: <VaultSign vault={vault} />,
					alias: vault.shortForm ?? undefined,
					note: vault.account,
				})),
			]}
			first={recentVaultIds
				.filter((id) => id !== item.vaultId)
				.slice(0, MOST_RECENT)}
			value={item.vaultId}
			onChoose={(vaultId) => {
				const target = vaultById.get(vaultId);
				const other = elsewhere.find((vault) => vault.vaultId === vaultId);
				if (other) void moveToAccount(item, other);
				else if (target && vaultId !== item.vaultId) void move(item, target);
			}}
			opened={{ isOpen, onChange, at }}
		/>
	);
}

/** The Vaults of the other Accounts that are open here. A locked Account takes nothing. */
function useVaultsElsewhere(accountId: string, isNeeded: boolean) {
	const { accounts } = useRuntimeSession();
	const snapshot = useRuntimeWritableVaults(isNeeded);
	if (snapshot.state !== "ready") return [];
	return snapshot.value.vaults.flatMap((vault) => {
		const owner = accounts.find((it) => it.accountId === vault.accountId);
		if (!owner || vault.accountId === accountId) return [];
		const account = labelOf(owner, accounts);
		return [{ ...vault, account } satisfies TargetElsewhere];
	});
}

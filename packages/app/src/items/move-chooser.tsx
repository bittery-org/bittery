import { creatableVaults } from "@bittery/client-runtime/presentation";
import { useI18n } from "@bittery/i18n/react";
import { Chooser } from "@bittery/ui";
import type { RefObject } from "react";
import { MOST_RECENT, useVaultChoices } from "../vaults/vault-look";
import { useItemActions } from "./item-actions";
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
	const { move } = useItemActions();
	return (
		<Chooser
			title={m.item_move_title()}
			ask={m.vault_find()}
			options={useVaultChoices(creatableVaults(sortedVaults))}
			first={recentVaultIds
				.filter((id) => id !== item.vaultId)
				.slice(0, MOST_RECENT)}
			value={item.vaultId}
			onChoose={(vaultId) => {
				const target = vaultById.get(vaultId);
				if (target && vaultId !== item.vaultId) void move(item, target);
			}}
			opened={{ isOpen, onChange, at }}
		/>
	);
}

import {
	creatableVaults,
	type RuntimeVaultOption,
} from "@bittery/client-runtime/presentation";
import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	Chooser,
	ChosenField,
	Dialog,
	DialogContent,
	DialogFooter,
	DialogHeader,
	DialogTitle,
	Field,
} from "@bittery/ui";
import { useState } from "react";
import { vaultChoices } from "../vaults/vault-look";
import { type Item, useItems } from "./items-provider";

/** Asks for the Vault that an Item goes to. */
export function MoveItemDialog({
	item,
	isMoving,
	onMove,
	onClose,
}: {
	item: Item;
	isMoving: boolean;
	onMove: (target: RuntimeVaultOption) => Promise<void>;
	onClose: () => void;
}) {
	const { m } = useI18n();
	const { sortedVaults } = useItems();
	const [targetId, setTargetId] = useState<string | null>(null);
	const targets = creatableVaults(sortedVaults).filter(
		(vault) => vault.id !== item.vaultId,
	);
	const target = targets.find((vault) => vault.id === targetId);
	const choices = vaultChoices(targets);
	return (
		<Dialog open onOpenChange={(open) => !open && !isMoving && onClose()}>
			<DialogContent data-testid="move-item-dialog">
				<DialogHeader>
					<DialogTitle>{m.item_move_title({ title: item.title })}</DialogTitle>
				</DialogHeader>
				<Field label={m.item_move_target()}>
					<Chooser
						title={m.item_move_target()}
						ask={m.vault_find()}
						options={choices}
						value={targetId}
						onChoose={setTargetId}
						trigger={
							<ChosenField
								label={m.item_move_target()}
								choice={choices.find(({ value }) => value === targetId)}
								placeholder={m.item_move_placeholder()}
							/>
						}
					/>
				</Field>
				<DialogFooter>
					<Button onClick={onClose} disabled={isMoving}>
						{m.cancel()}
					</Button>
					<Button
						variant="main"
						disabled={!target}
						busy={isMoving && m.item_moving()}
						onClick={() => target && void onMove(target)}
					>
						{m.item_move_action()}
					</Button>
				</DialogFooter>
			</DialogContent>
		</Dialog>
	);
}

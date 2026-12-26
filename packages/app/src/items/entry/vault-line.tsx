import { creatableVaults } from "@bittery/client-runtime/presentation";
import { useI18n } from "@bittery/i18n/react";
import { Chooser, ChosenField, Field } from "@bittery/ui";
import { useToast } from "../../frame/messages";
import { useMakeVault } from "../../vaults/use-make-vault";
import { MOST_RECENT, useVaultChoices } from "../../vaults/vault-look";
import { useItems } from "../items-provider";
import { useProblem } from "./lines";
import { useEntry } from "./use-entry-form";

/** Where the Item lies, and who sees it there. A Vault that is not there yet is made on the way. */
export function VaultLine() {
	const { m } = useI18n();
	const toast = useToast();
	const { draft, change } = useEntry();
	const { sortedVaults, recentVaultIds } = useItems();
	const makeVault = useMakeVault();
	const choices = useVaultChoices(creatableVaults(sortedVaults));
	const chosen = choices.find(({ value }) => value === draft.vaultId);
	const setVault = (vaultId: string) => change((now) => ({ ...now, vaultId }));
	return (
		<Field label={m.vault()} error={useProblem("vault")}>
			<Chooser
				title={m.vault()}
				ask={m.vault_find()}
				options={choices}
				first={recentVaultIds.slice(0, MOST_RECENT)}
				value={draft.vaultId}
				onChoose={setVault}
				create={{
					label: (name) => m.vault_new_named({ name }),
					onCreate: (name) =>
						void makeVault({ name }).then((vaultId) => {
							if (!vaultId) return;
							setVault(vaultId);
							toast(m.vault_made_for_you({ vault: name }));
						}),
				}}
				trigger={
					<ChosenField
						label={m.vault()}
						placeholder={m.vault_choose()}
						choice={
							chosen?.note === m.vault_you_alone()
								? { ...chosen, note: m.vault_only_you() }
								: chosen
						}
						data-testid="vault-field"
					/>
				}
			/>
		</Field>
	);
}

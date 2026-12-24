import { useI18n } from "@bittery/i18n/react";
import { Button, ManyChooser } from "@bittery/ui";
import { IconPlus } from "@bittery/ui/icons";
import { useItems } from "../items/items-provider";
import { useGiveAccess } from "../vaults/give-access";
import { firstNameOf } from "../vaults/people";
import { vaultChoices } from "../vaults/vault-look";
import type { TeamPerson } from "./use-team";
import { useVaultsToGive } from "./wished-vaults";

/** Gives a person what they wait for, and more Vaults that they do not have. */
export function GiveVaults({ person }: { person: TeamPerson }) {
	const { m } = useI18n();
	const { recentVaultIds } = useItems();
	const { give, isGiving } = useGiveAccess();
	const { userId, waitingVaults } = person;
	const isWaiting = waitingVaults.length > 0;
	const busy = isGiving(userId) && m.access_giving();
	const more = useVaultsToGive().filter(
		({ id, members }) =>
			!members.some((member) => member.userId === userId) &&
			!waitingVaults.some(({ vaultId }) => vaultId === id),
	);
	return (
		<>
			{more.length > 0 && (
				<ManyChooser
					title={m.person_which_vaults({ name: firstNameOf(person.name) })}
					ask={m.vault_find()}
					options={vaultChoices(more)}
					first={recentVaultIds}
					values={[]}
					onApply={(vaultIds) =>
						void give({
							people: [person],
							vaults: more
								.filter(({ id }) => vaultIds.includes(id))
								.map(({ id, name }) => ({ vaultId: id, name, role: "member" })),
						})
					}
					applyLabel={m.person_give()}
					trigger={
						<Button busy={!isWaiting && busy} data-testid="give-vaults">
							<IconPlus />
							{m.person_give_vaults()}
						</Button>
					}
				/>
			)}
			{isWaiting && (
				<Button
					variant="main"
					onClick={() => void give({ people: [person], vaults: waitingVaults })}
					busy={busy}
					data-testid="give-waiting-vaults"
				>
					{m.access_give()}
				</Button>
			)}
		</>
	);
}

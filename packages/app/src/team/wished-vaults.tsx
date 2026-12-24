import type { NamedVaultAccess } from "@bittery/client-runtime/protocol";
import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	ChosenManyField,
	FieldGroup,
	Line,
	Lines,
	ManyChooser,
} from "@bittery/ui";
import { IconPlus } from "@bittery/ui/icons";
import type { ReactElement } from "react";
import { useItems } from "../items/items-provider";
import { RoleMenu, vaultRoleName } from "../vaults/role-menu";
import { VaultSign, vaultChoices } from "../vaults/vault-look";

/** The Vaults that this person may give to others. */
export function useVaultsToGive() {
	const { sortedVaults } = useItems();
	return sortedVaults.filter(
		({ type, role }) =>
			type === "team" && (role === "owner" || role === "admin"),
	);
}

/** What somebody gets as soon as they have joined: which Vaults, and what they may do in each. */
export function WishedVaults({
	wishes,
	onChange,
}: {
	wishes: readonly NamedVaultAccess[];
	onChange: (wishes: NamedVaultAccess[]) => void;
}) {
	const { m } = useI18n();
	const { recentVaultIds } = useItems();
	const vaults = useVaultsToGive();
	const without = (vaultId: string) =>
		wishes.filter((wish) => wish.vaultId !== vaultId);
	const chooser = (trigger: ReactElement) => (
		<ManyChooser
			title={m.wished_vaults_choose()}
			ask={m.vault_find()}
			options={vaultChoices(vaults)}
			first={recentVaultIds}
			values={wishes.map(({ vaultId }) => vaultId)}
			onApply={(vaultIds) =>
				onChange(
					vaults
						.filter(({ id }) => vaultIds.includes(id))
						.map(
							({ id, name }) =>
								wishes.find(({ vaultId }) => vaultId === id) ?? {
									vaultId: id,
									name,
									role: "member",
								},
						),
				)
			}
			applyLabel={m.apply()}
			trigger={trigger}
		/>
	);
	const addButton = chooser(
		<Button
			variant="quiet"
			className="h-7 px-2.5 phone:h-9"
			data-testid="choose-vaults-button"
		>
			<IconPlus />
			{m.vault()}
		</Button>,
	);
	return (
		<FieldGroup
			label={m.vaults()}
			hasLines
			hint={wishes.length > 0 ? m.wished_vaults_wait() : m.wished_vaults_what()}
		>
			{wishes.length === 0 ? (
				<ChosenManyField
					choices={[]}
					onRemove={() => {}}
					removeLabel={({ label }) => label}
					addButton={() => addButton}
				/>
			) : (
				<div className="min-w-0 flex-1 pl-inset phone:pl-0">
					<Lines aria-label={m.vaults()}>
						{wishes.map((wish) => {
							const vault = vaults.find(({ id }) => id === wish.vaultId);
							return (
								<Line
									key={wish.vaultId}
									data-testid="wished-vault"
									picture={vault && <VaultSign vault={vault} />}
									title={wish.name}
									end={
										<RoleMenu
											role={wish.role}
											label={m.members_role_of({
												name: wish.name,
												role: vaultRoleName[wish.role](m),
											})}
											onChange={(role) =>
												onChange(
													wishes.map((each) =>
														each === wish ? { ...wish, role } : each,
													),
												)
											}
											removeLabel={m.wished_vaults_leave_out()}
											onRemove={() => onChange(without(wish.vaultId))}
										/>
									}
								/>
							);
						})}
					</Lines>
					<div className="-ml-2.5 py-1">{addButton}</div>
				</div>
			)}
		</FieldGroup>
	);
}

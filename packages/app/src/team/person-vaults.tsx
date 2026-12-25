import { errorText } from "@bittery/client-runtime/presentation";
import type {
	NamedVaultAccess,
	TeamMemberAccess,
} from "@bittery/client-runtime/protocol";
import { useRuntimeDismissWaitingVault } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { FieldGroup, IconButton, Line, Lines } from "@bittery/ui";
import { IconFolder, IconX } from "@bittery/ui/icons";
import { useState } from "react";
import { useToast } from "../frame/messages";
import { useItems } from "../items/items-provider";
import { MemberRole, RemoveFromVault } from "../vaults/member-role";
import { vaultRoleName } from "../vaults/role-menu";
import { VaultSign } from "../vaults/vault-look";
import { sharedVaults } from "./person-words";
import { TEAM_KEYS, type TeamPerson } from "./use-team";

/** Every Vault of a person: the ones that both see, the ones they wait for, and the ones only they see. */
export function PersonVaults({
	person: { userId, waitingVaults },
	allVaults = [],
}: {
	person: TeamPerson;
	/** What the Server says, for whoever may see it. */
	allVaults?: TeamMemberAccess["vaults"];
}) {
	const { m } = useI18n();
	const { sortedVaults } = useItems();
	const shared = sharedVaults(sortedVaults, userId);
	const hidden = allVaults.filter(
		({ id }) => !shared.some(({ vault }) => vault.id === id),
	);
	const [leftId, setLeftId] = useState<string | null>(null);
	const [isAsking, setIsAsking] = useState(false);
	const left = shared.find(({ vault }) => vault.id === leftId);
	return (
		<FieldGroup label={m.vaults()} hasLines>
			<Lines
				aria-label={m.vaults()}
				className="pl-inset phone:pl-0 [&>li>div]:min-h-10"
			>
				{shared.map(({ vault, member }) => (
					<Line
						key={vault.id}
						data-testid="person-vault"
						data-vault-id={vault.id}
						picture={<VaultSign vault={vault} />}
						title={vault.name}
						end={
							<MemberRole
								vault={vault}
								member={member}
								onRemove={() => {
									setLeftId(vault.id);
									setIsAsking(true);
								}}
							/>
						}
					/>
				))}
				{waitingVaults.map((wish) => (
					<WaitingVault key={wish.vaultId} userId={userId} wish={wish} />
				))}
				{hidden.map(({ id, name, role }) => (
					<Line
						key={id}
						data-testid="person-hidden-vault"
						picture={<IconFolder />}
						title={
							<>
								{name}{" "}
								<span className="text-ink-quiet text-small">
									{m.person_vault_hidden()}
								</span>
							</>
						}
						end={
							<span className="text-ink-quiet text-small">
								{vaultRoleName[role](m)}
							</span>
						}
					/>
				))}
				{shared.length + waitingVaults.length + hidden.length === 0 && (
					<Line
						title={
							<span className="text-ink-quiet">{m.person_no_vault()}</span>
						}
					/>
				)}
			</Lines>
			{left && (
				<RemoveFromVault
					vault={left.vault}
					member={left.member}
					isOpen={isAsking}
					onChange={setIsAsking}
				/>
			)}
		</FieldGroup>
	);
}

/** Somebody meant to give it to this person. It waits until it is given, or until somebody lets it go. */
function WaitingVault({
	userId,
	wish: { vaultId, name, role },
}: {
	userId: string;
	wish: NamedVaultAccess;
}) {
	const { m } = useI18n();
	const toast = useToast();
	const vault = useItems().vaultById.get(vaultId);
	const dismissal = useRuntimeDismissWaitingVault(TEAM_KEYS);
	return (
		<Line
			data-testid="person-waiting-vault"
			picture={vault && <VaultSign vault={vault} />}
			title={name}
			end={
				<>
					<span className="text-ink-quiet text-small">
						{vaultRoleName[role](m)}, {m.person_vault_waits()}
					</span>
					<IconButton
						label={m.person_vault_not_give({ vault: name })}
						disabled={dismissal.isPending}
						onClick={() =>
							dismissal.mutate(
								{ userId, vaultId },
								{ onError: (error) => toast.error(errorText(error)) },
							)
						}
						className="-mr-1.5"
					>
						<IconX />
					</IconButton>
				</>
			}
		/>
	);
}

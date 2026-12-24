import { useRuntimeTeamMemberAccess } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, DialogFooter, FieldGroup, Line, Lines } from "@bittery/ui";
import { IconLock } from "@bittery/ui/icons";
import { useState } from "react";
import { useItems } from "../items/items-provider";
import { MemberRole, RemoveFromVault } from "../vaults/member-role";
import { VaultSign } from "../vaults/vault-look";
import { HiddenVaults, PersonActivity } from "./person-activity";
import { sharedVaults, teamRoleName } from "./person-words";
import type { TeamPerson } from "./use-team";

/** What somebody may do in the Team, and which Vaults this person shares with them. */
export function PersonCard({
	person,
	isMe,
	canManage,
	onRemove,
	onLeave,
}: {
	person: TeamPerson;
	isMe: boolean;
	/** Owners and admins see where somebody is signed in, and all of their Vaults. */
	canManage: boolean;
	/** Only for whoever may. */
	onRemove?: () => void;
	onLeave?: () => void;
}) {
	const { m } = useI18n();
	const { sortedVaults } = useItems();
	const shared = sharedVaults(sortedVaults, person.userId);
	const read = useRuntimeTeamMemberAccess(
		canManage && !isMe ? person.userId : null,
	);
	const access = read.status === "ready" ? read.data : undefined;
	const hidden = (access?.vaults ?? []).filter(
		({ id }) => !shared.some(({ vault }) => vault.id === id),
	);
	const [leftId, setLeftId] = useState<string | null>(null);
	const [isAsking, setIsAsking] = useState(false);
	const left = shared.find(({ vault }) => vault.id === leftId);
	return (
		<div className="grid gap-2 [--form-label:var(--spacing-label)] phone:flex phone:flex-1 phone:flex-col phone:gap-2.5">
			{!isMe && (
				<FieldGroup
					label={m.person_role()}
					hint={
						person.role === "member"
							? m.person_role_member_text()
							: m.person_role_admin_text()
					}
				>
					<span className="flex h-9 items-center pl-inset phone:h-11 phone:pl-0">
						{teamRoleName[person.role](m)}
					</span>
				</FieldGroup>
			)}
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
					{person.skippedVaults.map((name) => (
						<Line
							key={name}
							picture={<IconLock />}
							title={name}
							end={
								<span className="text-ink-quiet text-small">
									{m.person_vault_waits()}
								</span>
							}
						/>
					))}
					<HiddenVaults vaults={hidden} />
					{shared.length + person.skippedVaults.length + hidden.length ===
						0 && (
						<Line
							title={
								<span className="text-ink-quiet">{m.person_no_vault()}</span>
							}
						/>
					)}
				</Lines>
			</FieldGroup>
			{access && <PersonActivity {...access} />}
			{left && (
				<RemoveFromVault
					vault={left.vault}
					member={left.member}
					isOpen={isAsking}
					onChange={setIsAsking}
				/>
			)}
			{(onRemove || onLeave) && (
				<DialogFooter className="mt-1">
					<Button
						variant="quiet"
						onClick={onRemove ?? onLeave}
						data-testid={onRemove ? "remove-person" : "leave-team"}
						className="mr-auto -ml-3 text-danger-ink"
					>
						{onRemove ? m.person_remove() : m.team_leave()}
					</Button>
				</DialogFooter>
			)}
		</div>
	);
}

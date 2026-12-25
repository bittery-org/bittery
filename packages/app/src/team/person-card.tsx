import { errorText } from "@bittery/client-runtime/presentation";
import {
	useRuntimeTeamMemberAccess,
	useRuntimeUpdateTeamMemberRole,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, DialogFooter, FieldGroup, Segmented } from "@bittery/ui";
import { useToast } from "../frame/messages";
import { firstNameOf } from "../vaults/people";
import { Foldable } from "./foldable";
import { GiveVaults } from "./give-vaults";
import { PersonWords } from "./key-words";
import { PersonActivity } from "./person-activity";
import { PersonVaults } from "./person-vaults";
import { teamRoleName } from "./person-words";
import { TEAM_KEYS, type TeamPerson } from "./use-team";

/** What somebody may do in the Team, and which Vaults this person shares with them. */
export function PersonCard({
	person,
	teamId,
	isMe,
	canManage,
	onRemove,
	onLeave,
}: {
	person: TeamPerson;
	teamId: string;
	isMe: boolean;
	/** Owners and admins see where somebody is signed in, and all of their Vaults. */
	canManage: boolean;
	/** Only for whoever may. */
	onRemove?: () => void;
	onLeave?: () => void;
}) {
	const { m } = useI18n();
	const seesAccess = canManage && !isMe;
	const read = useRuntimeTeamMemberAccess(seesAccess ? person.userId : null);
	const access = read.status === "ready" ? read.data : undefined;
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
					<TeamRole person={person} teamId={teamId} canChange={canManage} />
				</FieldGroup>
			)}
			<PersonVaults person={person} allVaults={access?.vaults} />
			{seesAccess && (
				<PersonActivity
					access={access}
					isUnknown={read.status === "offline" || read.status === "failed"}
				/>
			)}
			{!isMe && (
				<Foldable
					label={m.key_words_of_person()}
					summary={m.key_words_show()}
					testId="person-words"
				>
					<PersonWords userId={person.userId} name={firstNameOf(person.name)} />
				</Foldable>
			)}
			<DialogFooter className="mt-1 empty:hidden">
				{(onRemove || onLeave) && (
					<Button
						variant="quiet"
						onClick={onRemove ?? onLeave}
						data-testid={onRemove ? "remove-person" : "leave-team"}
						className="mr-auto -ml-3 text-danger-ink"
					>
						{onRemove ? m.person_remove() : m.team_leave()}
					</Button>
				)}
				{!isMe && <GiveVaults person={person} />}
			</DialogFooter>
		</div>
	);
}

/** An owner or admin changes it with one click. The owner stays the owner. */
function TeamRole({
	person: { userId, role },
	teamId,
	canChange,
}: {
	person: TeamPerson;
	teamId: string;
	canChange: boolean;
}) {
	const { m } = useI18n();
	const toast = useToast();
	const change = useRuntimeUpdateTeamMemberRole(TEAM_KEYS);
	if (!canChange || role === "owner")
		return (
			<span className="flex h-9 items-center pl-inset phone:h-11 phone:pl-0">
				{teamRoleName[role](m)}
			</span>
		);
	return (
		<Segmented
			label={m.person_role()}
			value={role}
			onChange={(next) =>
				change.mutate(
					{ teamId, userId, role: next },
					{ onError: (error) => toast.error(errorText(error)) },
				)
			}
			options={[
				{ value: "member", label: m.team_role_member() },
				{ value: "admin", label: m.team_role_admin() },
			]}
		/>
	);
}

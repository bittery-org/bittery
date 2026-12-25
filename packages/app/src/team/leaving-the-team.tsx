import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import type { TeamPageData } from "@bittery/client-runtime/protocol";
import {
	useRuntimeClient,
	useRuntimeRemoveTeamMember,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Question, Switch, toast } from "@bittery/ui";
import { useQueryClient } from "@tanstack/react-query";
import { useId, useState } from "react";
import { useToast } from "../frame/messages";
import { useItems } from "../items/items-provider";
import { firstNameOf, peopleWord } from "../vaults/people";
import { useStrangers } from "../vaults/remembered-here";
import { sharedVaults } from "./person-words";
import { TEAM_KEYS, type TeamPerson } from "./use-team";
import { WhatLeavingMeans } from "./what-leaving-means";

/** Takes the Team and all its Vaults from a person. */
export function RemoveQuestion({
	teamId,
	person,
	onClose,
	onRemoved,
}: {
	teamId: string;
	person: TeamPerson | null;
	onClose: () => void;
	onRemoved: () => void;
}) {
	const { m } = useI18n();
	const toast = useToast();
	const { sortedVaults } = useItems();
	const removal = useRuntimeRemoveTeamMember(TEAM_KEYS);
	const { rememberKnown } = useStrangers();
	// The words stay while the question goes away.
	const [asked, setAsked] = useState(person);
	const [locksAccount, setLocksAccount] = useState(false);
	const lockId = useId();
	if (person && person !== asked) {
		setAsked(person);
		setLocksAccount(false);
	}
	const name = firstNameOf(asked?.name ?? "");
	const vaults = sharedVaults(sortedVaults, asked?.userId ?? "").map(
		({ vault }) => vault,
	);
	const remove = async () => {
		if (!person) return;
		const lockAccount = person.canBeLocked && locksAccount;
		try {
			const { vaultIdsDue, vaultsDueForOthers, membersChanged } =
				await removal.mutateAsync({
					teamId,
					userId: person.userId,
					lockAccount,
				});
			onRemoved();
			if (membersChanged)
				rememberKnown(vaults.filter(({ id }) => vaultIdsDue.includes(id)));
			const done = lockAccount ? m.person_removed_locked : m.person_removed;
			toast(done({ name }), {
				description: membersChanged
					? m.person_removed_strangers()
					: vaultIdsDue.length + vaultsDueForOthers > 0
						? m.person_removed_keys_due()
						: undefined,
			});
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
		} finally {
			onClose();
		}
	};
	return (
		<Question
			open={person !== null}
			onOpenChange={(open) => !open && onClose()}
			title={m.person_remove_question({ name })}
			cancelLabel={m.cancel()}
			confirmLabel={m.members_remove({ name })}
			isDangerous
			staysOpen
			busy={removal.isPending && m.members_removing()}
			testId="remove-person-question"
			onConfirm={() => void remove()}
		>
			<WhatLeavingMeans
				name={name}
				access={
					vaults.length > 0
						? m.person_remove_access({
								name,
								vaults: peopleWord(
									vaults.map((vault) => vault.name),
									3,
								),
							})
						: m.person_remove_sessions({ name })
				}
				vaultIds={vaults.map(({ id }) => id)}
			/>
			{asked?.canBeLocked && (
				<div className="mt-4 flex items-start justify-between gap-4 border-line border-t pt-4">
					<div>
						<label htmlFor={lockId} className="block font-medium">
							{m.account_lock()}
						</label>
						<p
							id={`${lockId}-text`}
							className="text-pretty text-ink-soft text-small"
						>
							{m.account_lock_text({ name })}
						</p>
					</div>
					<Switch
						id={lockId}
						aria-describedby={`${lockId}-text`}
						checked={locksAccount}
						disabled={removal.isPending}
						onCheckedChange={setLocksAccount}
						data-testid="lock-account"
					/>
				</div>
			)}
		</Question>
	);
}

/** Leaves the Team. That signs the person out everywhere, so the answer comes after this page is gone. */
export function LeaveQuestion({
	team,
	isOpen,
	onClose,
}: {
	team: NonNullable<TeamPageData["team"]>;
	isOpen: boolean;
	onClose: () => void;
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const queryClient = useQueryClient();
	const { accountId } = useItems();
	const [isLeaving, setIsLeaving] = useState(false);
	const leave = async () => {
		if (!accountId) return;
		setIsLeaving(true);
		try {
			await runtime.leaveTeam({ accountId, teamId: team.id });
			// Leaving ends the Session, so this is read on the page to unlock. It names nobody.
			toast(m.team_left());
		} catch (error) {
			toast.error(errorText(error));
		} finally {
			setIsLeaving(false);
			onClose();
			for (const queryKey of TEAM_KEYS)
				void queryClient.invalidateQueries({ queryKey });
		}
	};
	return (
		<Question
			open={isOpen}
			onOpenChange={(open) => !open && onClose()}
			title={m.team_leave_question({ team: team.name })}
			description={m.team_leave_text()}
			cancelLabel={m.cancel()}
			confirmLabel={m.team_leave()}
			isDangerous
			staysOpen
			busy={isLeaving && m.team_leaving()}
			testId="leave-team-question"
			onConfirm={() => void leave()}
		/>
	);
}

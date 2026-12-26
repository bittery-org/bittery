import { useI18n } from "@bittery/i18n/react";
import { Notice } from "@bittery/ui";
import { IconClock } from "@bittery/ui/icons";
import { firstNameOf } from "../vaults/people";
import { useTeam } from "./use-team";

/** Who still has to give this person Vaults, and how many. Nothing if none are on their way. */
export function useOwnWaitWord(): string | undefined {
	const { m } = useI18n();
	const team = useTeam().data?.team;
	if (!team || team.waitingVaultCount === 0) return undefined;
	const name = team.invitedBy
		? firstNameOf(team.invitedBy)
		: m.somebody_in_team();
	return team.waitingVaultCount === 1
		? m.own_wait_one({ name })
		: m.own_wait({ name, count: team.waitingVaultCount });
}

/** The same for whoever has Items of their own already, and so does not see the welcome any more. */
export function OwnWait() {
	const word = useOwnWaitWord();
	return (
		word && (
			<Notice
				role="status"
				data-testid="own-wait"
				sign={<IconClock />}
				title={word}
				className="mt-1"
			/>
		)
	);
}

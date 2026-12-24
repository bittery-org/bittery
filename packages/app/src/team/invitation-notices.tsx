import {
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { formatDate } from "@bittery/i18n/format/browser";
import { useI18n } from "@bittery/i18n/react";
import { Button, Notice } from "@bittery/ui";
import { IconUserPlus } from "@bittery/ui/icons";
import { useQuery } from "@tanstack/react-query";
import {
	MY_INVITATIONS_KEY,
	useAnswerInvitation,
} from "../runtime/use-answer-invitation";

/** Teams that wait for an answer of this person. */
export function InvitationNotices() {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const session = useRuntimeSession();
	const accountId = session.state === "unlocked" ? session.accountId : null;
	const answer = useAnswerInvitation();
	const { data: invitations = [] } = useQuery({
		queryKey: [...MY_INVITATIONS_KEY, accountId],
		queryFn: ({ signal }) => {
			if (!accountId) throw new Error("No unlocked Account");
			return runtime.listMyTeamInvitations({ accountId }, { signal });
		},
		enabled: accountId !== null,
		// Nothing tells this Device that somebody has invited this person.
		refetchOnMount: "always",
	});
	return invitations.map((invitation) => (
		<Notice
			key={invitation.id}
			sign={<IconUserPlus />}
			title={m.invitation_to({ team: invitation.teamName })}
			className="mt-1"
			action={
				<>
					<Button
						disabled={answer.isPending}
						onClick={() => answer.decline(invitation.id)}
						data-testid="invitation-decline-button"
					>
						{m.auth_invite_action_decline()}
					</Button>
					<Button
						variant="main"
						disabled={answer.isPending}
						onClick={() => answer.accept(invitation.id)}
					>
						{m.dashboard_pending_action_accept()}
					</Button>
				</>
			}
		>
			{m.invitation_from({
				person: invitation.invitedBy,
				date: formatDate(new Date(invitation.expiresAt), {
					day: "numeric",
					month: "long",
				}),
			})}
		</Notice>
	));
}

import type {
	RuntimeMyTeamInvitationAccept,
	RuntimeMyTeamInvitationDecline,
} from "@bittery/client-runtime/client";
import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import { useRuntimeServerCommand } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { apiQueryKeys } from "@bittery/shared/api-query";
import { useToast } from "../frame/messages";

type Answer = RuntimeMyTeamInvitationAccept | RuntimeMyTeamInvitationDecline;

export const MY_INVITATIONS_KEY = ["runtime", "myTeamInvitations"] as const;

/**
 * Accepts or declines an Invitation for the unlocked Account and says what came of it. `onSettled`
 * gets the certain answer, or `null` when the Invitation may still be open. Somebody who opened a link
 * passes its token, because an Invitation is only listed for a confirmed address.
 */
export function useAnswerInvitation(
	onSettled?: (answer: "accepted" | "declined" | null) => void,
	linkToken: string | null = null,
) {
	const { m } = useI18n();
	const toast = useToast();
	const command = useRuntimeServerCommand<
		{ invitationId: string; accept: boolean },
		Answer
	>({
		send: (runtime, accountId, { invitationId, accept }, signal) =>
			accept
				? runtime.acceptMyTeamInvitation(
						{ accountId, invitationId, linkToken },
						{ signal },
					)
				: runtime.declineMyTeamInvitation(
						{ accountId, invitationId, linkToken },
						{ signal },
					),
		invalidates: () => [MY_INVITATIONS_KEY, apiQueryKeys.teams.all],
	});

	const answer = (invitationId: string, accept: boolean) =>
		command.mutate(
			{ invitationId, accept },
			{
				onSuccess: (outcome) => {
					switch (outcome.type) {
						case "myTeamInvitationUncertain":
							toast.warning(m.dashboard_pending_toast_uncertain());
							onSettled?.(null);
							return;
						case "myTeamInvitationAccepted":
							toast.success(
								m.dashboard_pending_toast_joined({
									teamName: outcome.teamName,
								}),
							);
							break;
						case "myTeamInvitationAcceptRefreshRequired":
							toast.warning(
								m.dashboard_pending_toast_accept_refresh_required({
									teamName: outcome.teamName,
								}),
							);
							break;
						case "myTeamInvitationDeclined":
							toast.success(m.dashboard_pending_toast_declined());
					}
					onSettled?.(accept ? "accepted" : "declined");
				},
				onError: (error) => {
					if (isCancelled(error)) return;
					toast.error(
						errorText(
							error,
							accept ? m.team_invitation_error_refused() : undefined,
						),
					);
					onSettled?.(null);
				},
			},
		);

	return {
		accept: (invitationId: string) => answer(invitationId, true),
		decline: (invitationId: string) => answer(invitationId, false),
		isPending: command.isPending,
	};
}

import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeMutation,
} from "@bittery/client-runtime/react";
import { formatDate } from "@bittery/i18n/format/browser";
import { useI18n } from "@bittery/i18n/react";
import {
	Avatar,
	CopyButton,
	copyText,
	IconButton,
	Paper,
	PaperHeading,
	Question,
	Row,
	toast,
} from "@bittery/ui";
import { IconMail, IconX } from "@bittery/ui/icons";
import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useItems } from "../items/items-provider";
import { usePlatform } from "../platform";
import { InvitationLinkDialog } from "./invite-dialog";
import { type OpenInvitation, TEAM_KEYS } from "./use-team";

/** Whoever has not answered yet. Their link is only shown when it is made, so there can be a new one. */
export function OpenInvitations({
	teamId,
	invitations,
}: {
	teamId: string;
	invitations: readonly OpenInvitation[];
}) {
	const { m } = useI18n();
	const commands = useInvitationCommands(teamId);
	const [doomed, setDoomed] = useState<OpenInvitation | null>(null);
	const [asked, setAsked] = useState(doomed);
	if (doomed && doomed !== asked) setAsked(doomed);
	return (
		<>
			{invitations.length > 0 && (
				<>
					<PaperHeading>{m.invitations_open()}</PaperHeading>
					<Paper aria-label={m.invitations_open()}>
						{invitations.map((invitation) => (
							<InvitationRow
								key={invitation.id}
								invitation={invitation}
								isBusy={commands.isBusy}
								onNewLink={() => void commands.makeNewLink(invitation)}
								onWithdraw={() => setDoomed(invitation)}
							/>
						))}
					</Paper>
				</>
			)}
			<Question
				open={doomed !== null}
				onOpenChange={(open) => !open && setDoomed(null)}
				title={m.invitation_withdraw_question()}
				description={m.invitation_withdraw_text({ email: asked?.email ?? "" })}
				cancelLabel={m.cancel()}
				confirmLabel={m.invitation_withdraw()}
				isDangerous
				staysOpen
				busy={commands.isWithdrawing && m.invitation_withdrawing()}
				testId="withdraw-invitation-question"
				onConfirm={() =>
					doomed &&
					void commands.withdraw(doomed).finally(() => setDoomed(null))
				}
			/>
			<InvitationLinkDialog
				link={commands.linkToShow}
				onClose={commands.hideLink}
			/>
		</>
	);
}

function InvitationRow({
	invitation: { id, email, role, expiresAt },
	isBusy,
	onNewLink,
	onWithdraw,
}: {
	invitation: OpenInvitation;
	isBusy: boolean;
	onNewLink: () => void;
	onWithdraw: () => void;
}) {
	const { m } = useI18n();
	const date = formatDate(new Date(expiresAt), {
		day: "numeric",
		month: "long",
	});
	const isOver = Date.parse(expiresAt) < Date.now();
	return (
		<Row
			id={id}
			testId="invitation-row"
			look="tall"
			hasWideActions
			picture={<Avatar sign={<IconMail />} />}
			title={email}
			titleText={email}
			detail={[
				role === "admin" ? m.team_role_admin() : m.team_role_member(),
				isOver
					? m.invitation_was_until({ date })
					: m.invitation_until({ date }),
			].join(", ")}
			actions={
				<span className="pointer-events-auto flex items-center gap-1">
					<CopyButton
						place={linkPlace(id)}
						variant="quiet"
						disabled={isBusy}
						aria-label={m.invitation_new_link_for({ email })}
						data-testid="invitation-new-link"
						onClick={onNewLink}
					>
						{m.invitation_new_link()}
					</CopyButton>
					<IconButton
						label={m.invitation_withdraw_for({ email })}
						data-testid="invitation-withdraw"
						onClick={onWithdraw}
						className="phone:-mr-3 phone:ml-auto phone:size-11"
					>
						<IconX />
					</IconButton>
				</span>
			}
		/>
	);
}

const linkPlace = (invitationId: string) => `invitation:${invitationId}`;

/** Both belong to the list and not to a row: that goes before the answer has been said. */
function useInvitationCommands(teamId: string) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const queryClient = useQueryClient();
	const { accountId } = useItems();
	const { invitationUrl } = usePlatform();
	/** A new link that the browser did not want to copy so long after the click. */
	const [linkToShow, setLinkToShow] = useState<{
		token: string;
		email: string;
	} | null>(null);
	const address = ({ id }: OpenInvitation) => ({
		accountId: accountId ?? "",
		teamId,
		invitationId: id,
	});
	const renewal = useRuntimeMutation({
		accountId: () => accountId,
		mutationFn: (invitation: OpenInvitation, signal) =>
			runtime.resendTeamInvitation(address(invitation), { signal }),
	});
	const withdrawal = useRuntimeMutation({
		accountId: () => accountId,
		mutationFn: (invitation: OpenInvitation, signal) =>
			runtime.cancelTeamInvitation(address(invitation), { signal }),
	});
	const attempt = async (work: () => Promise<void>) => {
		try {
			await work();
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
		} finally {
			for (const queryKey of TEAM_KEYS)
				void queryClient.invalidateQueries({ queryKey });
		}
	};
	return {
		isBusy: renewal.isPending,
		isWithdrawing: withdrawal.isPending,
		linkToShow,
		hideLink: () => setLinkToShow(null),
		makeNewLink: (invitation: OpenInvitation) =>
			attempt(async () => {
				const answer = await renewal.mutateAsync(invitation);
				if (answer.type === "teamInvitationAdminUncertain")
					return void toast.warning(m.invitation_unclear());
				try {
					await copyText(invitationUrl(answer.token), {
						place: linkPlace(invitation.id),
						isSecret: true,
						announcement: m.item_copied_secret({ label: m.invite_link() }),
					});
					toast(m.invitation_new_link_copied());
				} catch {
					setLinkToShow({ token: answer.token, email: invitation.email });
				}
			}),
		withdraw: (invitation: OpenInvitation) =>
			attempt(async () => {
				const answer = await withdrawal.mutateAsync(invitation);
				if (answer.type === "teamInvitationAdminUncertain")
					toast.warning(m.invitation_unclear());
				else toast(m.invitation_withdrawn());
			}),
	};
}

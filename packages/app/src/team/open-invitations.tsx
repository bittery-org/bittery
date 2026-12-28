import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import type { NamedVaultAccess } from "@bittery/client-runtime/protocol";
import {
	useRuntimeClient,
	useRuntimeMutation,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	Avatar,
	Button,
	CopyButton,
	copyText,
	IconButton,
	Paper,
	PaperHeading,
	Question,
	Row,
} from "@bittery/ui";
import { IconMail, IconX } from "@bittery/ui/icons";
import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useToast } from "../frame/messages";
import { useItems } from "../items/items-provider";
import { useDesktopServer } from "../platform";
import { InvitationVaultsDialog } from "./invitation-vaults-dialog";
import { InvitationLinkDialog, type SentInvitation } from "./invite-dialog";
import { lastDayOf } from "./last-day";
import { type OpenInvitation, TEAM_KEYS } from "./use-team";
import { useVaultsToGive } from "./wished-vaults";

/** Whoever has not answered yet, or said no. Their link is only shown when it is made, so there can be a new one. */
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
	const [changed, setChanged] = useState<OpenInvitation | null>(null);
	const canGiveVaults = useVaultsToGive().length > 0;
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
								onVaults={
									canGiveVaults ? () => setChanged(invitation) : undefined
								}
								onNewLink={() => void commands.makeNewLink(invitation)}
								onWithdraw={() => setDoomed(invitation)}
								onRemove={() => void commands.remove(invitation)}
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
			<InvitationVaultsDialog
				invitation={changed}
				isSaving={commands.isSavingVaults}
				onSave={(invitation, vaults) =>
					void commands
						.setVaults({ invitation, vaults })
						.then((isSaved) => isSaved && setChanged(null))
				}
				onClose={() => setChanged(null)}
			/>
			<InvitationLinkDialog
				link={commands.linkToShow}
				onClose={commands.hideLink}
			/>
		</>
	);
}

function InvitationRow({
	invitation: { id, email, role, status, expiresAt, vaults },
	isBusy,
	onVaults,
	onNewLink,
	onWithdraw,
	onRemove,
}: {
	invitation: OpenInvitation;
	isBusy: boolean;
	onVaults?: () => void;
	onNewLink: () => void;
	onWithdraw: () => void;
	onRemove: () => void;
}) {
	const { m } = useI18n();
	const date = lastDayOf({ expiresAt });
	const isOver = Date.parse(expiresAt) < Date.now();
	const hasDeclined = status === "declined";
	const privateServer = useDesktopServer();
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
				hasDeclined
					? m.invitation_declined()
					: isOver
						? m.invitation_was_until({ date })
						: m.invitation_until({ date }),
			].join(", ")}
			actions={
				<span className="pointer-events-auto flex items-center gap-1">
					{onVaults && !hasDeclined && (
						<Button
							variant="quiet"
							onClick={onVaults}
							data-testid="invitation-vaults"
							aria-label={m.invitation_vaults_for({ email })}
						>
							{vaults.length === 0
								? m.person_give_vaults()
								: vaults.length === 1
									? m.person_one_vault()
									: m.person_vaults({ count: vaults.length })}
						</Button>
					)}
					{!hasDeclined && !privateServer && (
						<CopyButton
							place={linkPlace(id)}
							variant="quiet"
							disabled={isBusy}
							aria-label={m.invitation_new_link_for({ email })}
							data-testid="invitation-new-link"
							// It makes a link first, so its sign only comes with the check.
							className="not-data-copied:[&>span:first-child]:hidden"
							onClick={onNewLink}
						>
							{m.invitation_new_link()}
						</CopyButton>
					)}
					<IconButton
						label={
							hasDeclined
								? m.invitation_remove_for({ email })
								: m.invitation_withdraw_for({ email })
						}
						data-testid="invitation-withdraw"
						onClick={hasDeclined ? onRemove : onWithdraw}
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
	const toast = useToast();
	const runtime = useRuntimeClient();
	const queryClient = useQueryClient();
	const { accountId } = useItems();
	/** A new link that the browser did not want to copy so long after the click. */
	const [linkToShow, setLinkToShow] = useState<SentInvitation | null>(null);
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
	const wishes = useRuntimeMutation({
		accountId: () => accountId,
		mutationFn: (
			{
				invitation,
				vaults,
			}: { invitation: OpenInvitation; vaults: NamedVaultAccess[] },
			signal,
		) =>
			runtime.setTeamInvitationVaults(
				{ ...address(invitation), vaults },
				{ signal },
			),
	});
	/** Whether it worked. */
	const attempt = async (work: () => Promise<void>): Promise<boolean> => {
		try {
			await work();
			return true;
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
			return false;
		} finally {
			for (const queryKey of TEAM_KEYS)
				void queryClient.invalidateQueries({ queryKey });
		}
	};
	return {
		isBusy: renewal.isPending,
		isWithdrawing: withdrawal.isPending,
		isSavingVaults: wishes.isPending,
		setVaults: (change: Parameters<typeof wishes.mutateAsync>[0]) =>
			attempt(async () => {
				await wishes.mutateAsync(change);
				const count = change.vaults.length;
				toast(
					count === 0
						? m.invitation_vaults_none()
						: count === 1
							? m.invitation_vaults_one()
							: m.invitation_vaults_kept({ count }),
				);
			}),
		linkToShow,
		hideLink: () => setLinkToShow(null),
		makeNewLink: (invitation: OpenInvitation) =>
			attempt(async () => {
				const answer = await renewal.mutateAsync(invitation);
				if (answer.type === "teamInvitationAdminUncertain")
					return void toast.warning(m.invitation_unclear());
				try {
					await copyText(answer.link, {
						place: linkPlace(invitation.id),
						isSecret: true,
						announcement: m.item_copied_secret({ label: m.invite_link() }),
					});
					toast(m.invitation_new_link_copied());
				} catch {
					setLinkToShow({ ...invitation, link: answer.link });
				}
			}),
		withdraw: (invitation: OpenInvitation) =>
			attempt(async () => {
				const answer = await withdrawal.mutateAsync(invitation);
				if (answer.type === "teamInvitationAdminUncertain")
					toast.warning(m.invitation_unclear());
				else toast(m.invitation_withdrawn());
			}),
		remove: (invitation: OpenInvitation) =>
			attempt(async () => {
				await withdrawal.mutateAsync(invitation);
			}),
	};
}

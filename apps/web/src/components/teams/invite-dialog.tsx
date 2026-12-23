import { errorText } from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { apiQueryKeys } from "@bittery/shared/api-query";
import {
	Button,
	copyWithToast,
	Dialog,
	DialogContent,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
	DialogTrigger,
	Input,
	Label,
	Select,
	SelectContent,
	SelectItem,
	SelectTrigger,
	SelectValue,
	toast,
} from "@bittery/ui";
import { IconCopy as Copy, IconUsers as UserPlus } from "@bittery/ui/icons";
import { useMutation, useQueryClient } from "@tanstack/react-query";
import { useEffect, useRef, useState } from "react";
import { useI18n } from "@/providers/i18n-provider";
import { useRecipientKeyVerification } from "@/providers/recipient-key-verification-provider";

interface InviteDialogProps {
	teamId: string;
}

type InvitationGestureResult =
	| { type: "created"; token: string }
	| { type: "createdUnprovisioned"; invitationId: string }
	| { type: "uncertain" };

export function InviteDialog({ teamId }: InviteDialogProps) {
	const [open, setOpen] = useState(false);
	const [email, setEmail] = useState("");
	const [role, setRole] = useState<"admin" | "member">("member");
	const [inviteLink, setInviteLink] = useState<string | null>(null);
	const [unprovisionedInvitationId, setUnprovisionedInvitationId] = useState<
		string | null
	>(null);
	const runtime = useRuntimeClient();
	const session = useRuntimeSession();
	const verification = useRecipientKeyVerification();
	const queryClient = useQueryClient();
	const { m } = useI18n();
	const active = useRef<{
		controller: AbortController;
		accountId?: string;
		continuationId?: string;
	} | null>(null);
	const accountId = session.state === "unlocked" ? session.accountId : null;

	useEffect(() => {
		const flight = active.current;
		if (flight?.accountId && flight.accountId !== accountId) {
			flight.controller.abort();
			if (flight.continuationId)
				void runtime
					.releaseInvitationContinuation({
						accountId: flight.accountId,
						continuationId: flight.continuationId,
					})
					.catch(() => undefined);
		}
	}, [accountId, runtime]);
	useEffect(
		() => () => {
			const flight = active.current;
			flight?.controller.abort();
			if (flight?.accountId && flight.continuationId)
				void runtime
					.releaseInvitationContinuation({
						accountId: flight.accountId,
						continuationId: flight.continuationId,
					})
					.catch(() => undefined);
		},
		[runtime],
	);

	const inviteMutation = useMutation({
		mutationFn: async (input: {
			teamId: string;
			email: string;
			role: "admin" | "member";
		}): Promise<InvitationGestureResult> => {
			const flight = {
				controller: new AbortController(),
				accountId: "",
				continuationId: "",
			};
			active.current = flight;
			const progress: {
				createdPending: { invitationId: string } | null;
				provisioningStarted: boolean;
			} = { createdPending: null, provisioningStarted: false };
			try {
				return await verification.run(async (gesture) => {
					flight.accountId = gesture.accountId;
					const created = await runtime.createTeamInvitation(
						{
							accountId: gesture.accountId,
							teamId: input.teamId,
							email: input.email,
							role: input.role,
						},
						{ signal: gesture.signal },
					);
					if (created.type === "teamInvitationUncertain")
						return { type: "uncertain" };
					progress.createdPending = { invitationId: created.invitationId };
					if (!created.candidate)
						return { type: "created", token: created.token };
					if (!created.continuationId) return { type: "uncertain" };
					flight.continuationId = created.continuationId;
					await gesture.checkActive();
					await gesture.approvedKey({
						recipientUserId: created.candidate.recipientUserId,
						publicKey: created.candidate.publicKey,
						label: input.email,
					});
					await gesture.checkActive();
					progress.provisioningStarted = true;
					const provisioned = await runtime.provisionTeamInvitation(
						{
							accountId: gesture.accountId,
							continuationId: created.continuationId,
						},
						{ signal: gesture.signal },
					);
					if (provisioned.type === "teamInvitationProvisioningNotRequired")
						return { type: "created", token: created.token };
					if (provisioned.type === "teamInvitationUncertain")
						return { type: "uncertain" };
					return { type: "created", token: provisioned.token };
				}, flight.controller.signal);
			} catch (error) {
				// The first Server send is confirmed. If the human verification ended
				// before Core could attempt any replacement, keep that exact pending
				// Invitation distinct from one whose Vault access is unknown.
				const currentSession = runtime.session().getSnapshot();
				if (
					progress.createdPending &&
					!flight.controller.signal.aborted &&
					currentSession.state === "unlocked" &&
					currentSession.accountId === flight.accountId
				) {
					return progress.provisioningStarted
						? { type: "uncertain" }
						: {
								type: "createdUnprovisioned",
								invitationId: progress.createdPending.invitationId,
							};
				}
				throw error;
			} finally {
				if (flight.accountId && flight.continuationId)
					await runtime
						.releaseInvitationContinuation({
							accountId: flight.accountId,
							continuationId: flight.continuationId,
						})
						.catch(() => undefined);
				if (active.current === flight) active.current = null;
			}
		},
		onSuccess: async (data) => {
			if (data.type !== "created") {
				setInviteLink(null);
				setUnprovisionedInvitationId(
					data.type === "createdUnprovisioned" ? data.invitationId : null,
				);
				toast.warning(m.recipient_key_invite_incomplete());
				await queryClient.invalidateQueries({
					queryKey: apiQueryKeys.teams.all,
				});
				return;
			}
			setUnprovisionedInvitationId(null);
			const url = `${window.location.origin}/invite/${data.token}`;
			setInviteLink(url);
			toast.success(m.team_invite_dialog_toast_created());
			await queryClient.invalidateQueries({ queryKey: apiQueryKeys.teams.all });
		},
		onError: (error: Error) => {
			toast.error(errorText(error, m.team_invite_dialog_error_refused()));
			// A lost first-send reply can still have created a pending Invitation.
			void queryClient.invalidateQueries({ queryKey: apiQueryKeys.teams.all });
		},
	});

	const handleSubmit = (e: React.FormEvent) => {
		e.preventDefault();
		if (!email.trim()) return;
		setUnprovisionedInvitationId(null);
		// Accounts keep their address in lower case, and an Invitation has to match it exactly.
		inviteMutation.mutate({ teamId, email: email.trim().toLowerCase(), role });
	};

	const handleOpenChange = (nextOpen: boolean) => {
		setOpen(nextOpen);
		if (!nextOpen) {
			const flight = active.current;
			flight?.controller.abort();
			if (flight?.accountId && flight.continuationId)
				void runtime
					.releaseInvitationContinuation({
						accountId: flight.accountId,
						continuationId: flight.continuationId,
					})
					.catch(() => undefined);
			setEmail("");
			setRole("member");
			setInviteLink(null);
			setUnprovisionedInvitationId(null);
		}
	};

	return (
		<Dialog open={open} onOpenChange={handleOpenChange}>
			<DialogTrigger asChild>
				<Button size="sm" className="h-8 px-2 sm:px-3">
					<UserPlus className="mr-1.5 h-3.5 w-3.5" />
					<span className="text-xs">{m.team_invite_dialog_trigger()}</span>
				</Button>
			</DialogTrigger>
			<DialogContent
				className="max-h-[85vh] overflow-y-auto"
				data-testid="invite-dialog"
			>
				<form onSubmit={handleSubmit}>
					<DialogHeader>
						<DialogTitle>{m.team_invite_dialog_title()}</DialogTitle>
						<DialogDescription>
							{m.team_invite_dialog_description()}
						</DialogDescription>
					</DialogHeader>
					<div className="grid gap-4 py-4">
						<div className="grid gap-2">
							<Label htmlFor="email">
								{m.team_invite_dialog_field_email()}
							</Label>
							<Input
								id="email"
								type="email"
								value={email}
								onChange={(e) => setEmail(e.target.value)}
								placeholder={m.team_invite_dialog_placeholder_email()}
								autoFocus
							/>
						</div>
						<div className="grid gap-2">
							<Label htmlFor="role">{m.team_invite_dialog_field_role()}</Label>
							<Select
								value={role}
								onValueChange={(v: "admin" | "member") => setRole(v)}
							>
								<SelectTrigger>
									<SelectValue />
								</SelectTrigger>
								<SelectContent>
									<SelectItem value="member">{m.team_role_member()}</SelectItem>
									<SelectItem value="admin">{m.team_role_admin()}</SelectItem>
								</SelectContent>
							</Select>
							<p className="text-muted-foreground text-xs">
								{m.team_invite_dialog_hint_role()}
							</p>
						</div>
						{inviteLink && (
							<div className="rounded-md border bg-muted/40 p-3">
								<p className="mb-2 font-medium text-sm">
									{m.team_invite_dialog_invite_link_title()}
								</p>
								<p
									className="break-all text-muted-foreground text-xs"
									data-testid="invite-link-value"
								>
									{inviteLink}
								</p>
								<Button
									type="button"
									variant="outline"
									size="sm"
									className="mt-3"
									onClick={() =>
										copyWithToast(
											inviteLink,
											m.team_invite_dialog_invite_link_copy_label(),
											m,
										)
									}
								>
									<Copy className="mr-2 h-4 w-4" />
									{m.team_invite_dialog_invite_link_copy_button()}
								</Button>
							</div>
						)}
						{unprovisionedInvitationId && (
							<div
								className="rounded-md border bg-muted/40 p-3 text-sm"
								data-testid="invite-unprovisioned"
								role="status"
							>
								<p>{m.recipient_key_invite_incomplete()}</p>
								<code className="mt-2 block text-xs">
									{unprovisionedInvitationId}
								</code>
							</div>
						)}
					</div>
					<DialogFooter>
						<Button
							type="button"
							variant="outline"
							onClick={() => handleOpenChange(false)}
						>
							{m.team_common_action_cancel()}
						</Button>
						<Button
							type="submit"
							disabled={inviteMutation.isPending}
							data-testid="invite-submit-button"
						>
							{inviteMutation.isPending
								? m.team_invite_dialog_button_sending()
								: m.team_invite_dialog_button_create_invitation()}
						</Button>
					</DialogFooter>
				</form>
			</DialogContent>
		</Dialog>
	);
}

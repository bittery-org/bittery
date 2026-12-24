import { errorText } from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeItemsView,
	useRuntimeMutation,
} from "@bittery/client-runtime/react";
import { apiQueryKeys } from "@bittery/shared/api-query";
import {
	Button,
	Checkbox,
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
import { useQueryClient } from "@tanstack/react-query";
import { useState } from "react";
import { useI18n } from "@/providers/i18n-provider";

interface InviteDialogProps {
	teamId: string;
}

export function InviteDialog({ teamId }: InviteDialogProps) {
	const [open, setOpen] = useState(false);
	const [email, setEmail] = useState("");
	const [role, setRole] = useState<"admin" | "member">("member");
	const [vaultIds, setVaultIds] = useState<ReadonlySet<string>>(new Set());
	const [inviteLink, setInviteLink] = useState<string | null>(null);
	const runtime = useRuntimeClient();
	const { accountId, vaults } = useRuntimeItemsView();
	const queryClient = useQueryClient();
	const { m } = useI18n();
	const shared = vaults.filter(
		(vault) =>
			vault.type === "team" &&
			(vault.role === "owner" || vault.role === "admin"),
	);
	const refresh = () =>
		queryClient.invalidateQueries({ queryKey: apiQueryKeys.teams.all });

	const inviteMutation = useRuntimeMutation({
		accountId: () => accountId,
		mutationFn: (_input: undefined, signal) => {
			if (!accountId) throw new Error("No unlocked Account");
			const chosen = shared.filter((vault) => vaultIds.has(vault.id));
			return runtime.createTeamInvitation(
				{
					accountId,
					teamId,
					email: email.trim(),
					role,
					vaults: chosen.map(({ id }) => ({ vaultId: id, role: "member" })),
				},
				{ signal },
			);
		},
	});

	const handleSubmit = (e: React.FormEvent) => {
		e.preventDefault();
		if (!email.trim()) return;
		inviteMutation.mutate(undefined, {
			onSuccess: (created) => {
				if (created.type === "teamInvitationUncertain") {
					setInviteLink(null);
					toast.warning(m.team_invite_dialog_toast_uncertain());
				} else {
					setInviteLink(`${window.location.origin}/invite/${created.token}`);
					toast.success(m.team_invite_dialog_toast_created());
				}
				void refresh();
			},
			onError: (error) => {
				toast.error(errorText(error, m.team_invite_dialog_error_refused()));
				// A lost answer may still have made an Invitation.
				void refresh();
			},
		});
	};

	const handleOpenChange = (nextOpen: boolean) => {
		setOpen(nextOpen);
		if (!nextOpen) {
			setEmail("");
			setRole("member");
			setVaultIds(new Set());
			setInviteLink(null);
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
						{shared.length > 0 && (
							<fieldset className="grid gap-2">
								<legend className="mb-2 font-medium text-sm">
									{m.team_invite_dialog_field_vaults()}
								</legend>
								{shared.map((vault) => (
									<Label key={vault.id} className="font-normal">
										<Checkbox
											checked={vaultIds.has(vault.id)}
											onCheckedChange={(checked) =>
												setVaultIds((chosen) => {
													const next = new Set(chosen);
													if (checked === true) next.add(vault.id);
													else next.delete(vault.id);
													return next;
												})
											}
										/>
										{vault.name}
									</Label>
								))}
								<p className="text-muted-foreground text-xs">
									{m.team_invite_dialog_hint_vaults()}
								</p>
							</fieldset>
						)}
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

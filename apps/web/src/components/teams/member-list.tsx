import { errorText, refusalText } from "@bittery/client-runtime/presentation";
import type { TeamPageMember } from "@bittery/client-runtime/protocol";
import {
	useRuntimeGiveAccess,
	useRuntimeRemoveTeamMember,
} from "@bittery/client-runtime/react";
import { formatDate } from "@bittery/i18n/format/browser";
import { apiQueryKeys } from "@bittery/shared/api-query";
import {
	Avatar,
	AvatarFallback,
	Badge,
	Button,
	ConfirmDialog,
	toast,
} from "@bittery/ui";
import { IconUser as UserMinus } from "@bittery/ui/icons";
import { PersonKeyWords } from "@/components/settings/key-words";
import { useI18n } from "@/providers/i18n-provider";

const REFRESHED_KEYS = [apiQueryKeys.teams.all];

interface MemberListProps {
	teamId: string;
	members: readonly TeamPageMember[];
	currentUserId?: string;
	canManageMembers: boolean;
}

export function MemberList({
	teamId,
	members,
	currentUserId,
	canManageMembers,
}: MemberListProps) {
	const removal = useRuntimeRemoveTeamMember(REFRESHED_KEYS);
	const access = useRuntimeGiveAccess(REFRESHED_KEYS);
	const { m } = useI18n();

	const handleRemoveMember = (userId: string) => {
		removal.mutate(
			{ teamId, userId },
			{
				onSuccess: ({ vaultIdsDue, vaultsDueForOthers, membersChanged }) => {
					const due = [
						vaultIdsDue.length > 0 && m.team_members_toast_keys_due(),
						membersChanged && m.error_vault_members_changed(),
						vaultsDueForOthers === 1 &&
							m.team_members_toast_keys_due_others_single(),
						vaultsDueForOthers > 1 &&
							m.team_members_toast_keys_due_others_plural({
								count: vaultsDueForOthers,
							}),
					].filter(Boolean);
					toast.success(
						m.team_members_toast_remove_success(),
						due.length > 0 ? { description: due.join(" ") } : undefined,
					);
				},
				onError: (error) => {
					toast.error(errorText(error));
				},
			},
		);
	};

	const handleGiveAccess = (member: TeamPageMember) => {
		access.mutate(
			{ userIds: [member.userId], vaults: member.waitingVaults },
			{
				onSuccess: (results) => {
					const refused = results.flatMap(({ vaultId, refused }) => {
						const vault = member.waitingVaults.find(
							(waiting) => waiting.vaultId === vaultId,
						);
						return vault && refused ? [{ name: vault.name, refused }] : [];
					});
					const [first] = refused;
					if (!first) {
						toast.success(m.team_members_toast_access_given());
						return;
					}
					toast.error(
						m.team_members_toast_access_refused({
							vaults: refused.map(({ name }) => name).join(", "),
						}),
						{ description: refusalText(first.refused) },
					);
				},
				onError: (error) => {
					toast.error(errorText(error));
				},
			},
		);
	};

	const getInitials = (name: string) =>
		name
			.split(" ")
			.map((n) => n[0])
			.join("")
			.toUpperCase()
			.slice(0, 2);

	const getRoleLabel = (role: TeamPageMember["role"]) => {
		switch (role) {
			case "owner":
				return m.team_members_role_owner();
			case "admin":
				return m.team_role_admin();
			default:
				return m.team_role_member();
		}
	};

	const getVaultRoleLabel = (
		role: TeamPageMember["waitingVaults"][number]["role"],
	) => {
		switch (role) {
			case "admin":
				return m.vaults_common_role_admin();
			case "read-only":
				return m.vaults_common_role_read_only();
			default:
				return m.vaults_common_role_member();
		}
	};

	const getRoleBadgeVariant = (role: TeamPageMember["role"]) => {
		if (role === "owner") return "default" as const;
		if (role === "admin") return "secondary" as const;
		return "outline" as const;
	};

	if (members.length === 0) {
		return (
			<p className="py-8 text-center text-muted-foreground">
				{m.team_members_empty()}
			</p>
		);
	}

	return (
		<div className="grid gap-3 sm:grid-cols-2">
			{members.map((member) => {
				const isCurrentUser = member.userId === currentUserId;
				const canRemove =
					canManageMembers && !isCurrentUser && member.role !== "owner";

				return (
					<div
						key={member.userId}
						className="group relative overflow-hidden rounded-xl border border-border/70 bg-card/90 p-4 transition-all hover:-translate-y-0.5 hover:shadow-md"
						data-testid="member-row"
						data-member-id={member.userId}
						data-member-email={member.email}
					>
						<div className="flex items-start gap-3.5">
							<Avatar className="h-10 w-10 border shadow-sm">
								<AvatarFallback className="font-medium text-xs">
									{getInitials(member.name)}
								</AvatarFallback>
							</Avatar>
							<div className="min-w-0 flex-1">
								<div className="flex items-center gap-2">
									<span className="truncate font-medium text-sm">
										{member.name}
									</span>
									{isCurrentUser && (
										<Badge
											variant="outline"
											className="border-primary/30 bg-primary/10 text-[10px] text-primary"
										>
											{m.team_members_badge_you()}
										</Badge>
									)}
								</div>
								<p className="truncate text-muted-foreground text-xs">
									{member.email}
								</p>
							</div>
							<Badge
								variant={getRoleBadgeVariant(member.role)}
								className="shrink-0"
							>
								{getRoleLabel(member.role)}
							</Badge>
						</div>

						{member.waitingVaults.length > 0 && (
							<div className="mt-3 flex items-center gap-3">
								<p className="text-muted-foreground text-xs" role="status">
									{m.team_members_waiting_vaults({
										vaults: member.waitingVaults
											.map(
												({ name, role }) =>
													`${name} (${getVaultRoleLabel(role)})`,
											)
											.join(", "),
									})}
								</p>
								<Button
									size="sm"
									className="ml-auto h-7 px-2 text-xs"
									disabled={access.isPending}
									onClick={() => handleGiveAccess(member)}
								>
									{m.team_members_action_give_access()}
								</Button>
							</div>
						)}

						{!isCurrentUser && (
							<PersonKeyWords
								userId={member.userId}
								startsOpen={member.waitingVaults.length > 0}
							/>
						)}

						<div className="mt-3 flex items-center justify-between border-t pt-3">
							<span className="text-muted-foreground text-xs">
								{member.joinedAt
									? m.team_members_joined_date({
											date: formatDate(member.joinedAt, {
												month: "short",
												day: "numeric",
												year: "numeric",
											}),
										})
									: m.team_members_joined_none()}
							</span>

							{canRemove && (
								<div className="flex items-center gap-1">
									<ConfirmDialog
										trigger={
											<Button
												variant="ghost"
												size="sm"
												disabled={removal.isPending}
												className="h-7 gap-1.5 px-2 text-muted-foreground text-xs hover:text-foreground"
											>
												<UserMinus className="h-3.5 w-3.5" />
												{m.team_members_action_remove()}
											</Button>
										}
										title={m.team_members_remove_dialog_title()}
										description={m.team_members_remove_dialog_description({
											name: member.name,
										})}
										cancelLabel={m.team_common_action_cancel()}
										confirmLabel={
											removal.isPendingFor(member.userId)
												? m.team_members_remove_dialog_action_removing()
												: m.team_members_remove_dialog_action_confirm()
										}
										onConfirm={() => handleRemoveMember(member.userId)}
										busy={removal.isPending}
									/>
								</div>
							)}
						</div>
					</div>
				);
			})}
		</div>
	);
}

import { isConnectionRequired } from "@bittery/client-runtime/presentation";
import { useRuntimeDeleteTeam } from "@bittery/client-runtime/react";
import { apiQueryKeys } from "@bittery/shared/api-query";
import { Button, ConfirmDialog, Input, Label, toast } from "@bittery/ui";
import { IconTrash as Trash2 } from "@bittery/ui/icons";
import { useNavigate } from "@tanstack/react-router";
import { useState } from "react";
import { useI18n } from "@/providers/i18n-provider";

/** The Team page's own reads, refreshed with the Runtime's reads after a deletion. */
const TEAM_PAGE_KEYS = [apiQueryKeys.teams.all];

interface DeleteTeamDialogProps {
	teamId: string;
	teamName: string;
}

export function DeleteTeamDialog({ teamId, teamName }: DeleteTeamDialogProps) {
	const [open, setOpen] = useState(false);
	const [confirmText, setConfirmText] = useState("");
	const navigate = useNavigate();
	const { m } = useI18n();

	// A closed, online-only Runtime command. The Account's new personal Team reaches the
	// Replica through Sync; after every answered outcome the hook refreshes the Team, Billing
	// and current-User reads and the Team page.
	//
	// Accepted behaviour for a lost reply: `CONNECTION_REQUIRED` may follow a deletion the
	// Server already applied, and nothing can be re-read to find out while offline. The dialog
	// therefore reports the connection problem and stays open, and the hook re-reads those
	// same reads once the host is online again; retrying then either deletes the Team or is
	// refused because it is no longer the current Team.
	const deleteMutation = useRuntimeDeleteTeam(TEAM_PAGE_KEYS);

	const handleDelete = () => {
		if (confirmText !== teamName) {
			toast.error(m.team_delete_dialog_toast_confirm_name_required());
			return;
		}
		deleteMutation.mutate(
			{ teamId },
			{
				onSuccess: () => {
					toast.success(m.team_delete_dialog_toast_deleted());
					setOpen(false);
					navigate({ to: "/team" });
				},
				onError: (error) => {
					toast.error(
						isConnectionRequired(error)
							? m.server_command_offline()
							: error instanceof Error
								? error.message
								: m.server_read_failed_description(),
					);
				},
			},
		);
	};

	const handleOpenChange = (isOpen: boolean) => {
		setOpen(isOpen);
		if (!isOpen) {
			setConfirmText("");
		}
	};

	return (
		<ConfirmDialog
			open={open}
			onOpenChange={handleOpenChange}
			trigger={
				<Button variant="destructive">
					<Trash2 className="mr-2 h-4 w-4" />
					{m.team_delete_dialog_trigger()}
				</Button>
			}
			title={m.team_delete_dialog_title()}
			description={
				<>
					{m.team_delete_dialog_description_prefix()}{" "}
					<strong>{teamName}</strong>{" "}
					{m.team_delete_dialog_description_suffix()}
				</>
			}
			cancelLabel={m.team_common_action_cancel()}
			confirmLabel={
				deleteMutation.isPending
					? m.team_delete_dialog_action_deleting()
					: m.team_delete_dialog_action_confirm()
			}
			onConfirm={handleDelete}
			busy={deleteMutation.isPending}
			confirmDisabled={confirmText !== teamName}
			destructive
		>
			<div className="grid gap-2 py-4">
				<Label htmlFor="confirmTeamName">
					{m.team_delete_dialog_confirm_label_prefix()}{" "}
					<strong>{teamName}</strong>{" "}
					{m.team_delete_dialog_confirm_label_suffix()}
				</Label>
				<Input
					id="confirmTeamName"
					value={confirmText}
					onChange={(e) => setConfirmText(e.target.value)}
					placeholder={m.team_delete_dialog_placeholder_team_name()}
				/>
			</div>
		</ConfirmDialog>
	);
}

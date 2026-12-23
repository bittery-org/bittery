import { isConnectionRequired } from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { Button, ConfirmDialog, toast } from "@bittery/ui";
import { IconLogOut as LogOut } from "@bittery/ui/icons";
import { useState } from "react";
import { useI18n } from "@/providers/i18n-provider";
import { useQueryInvalidator } from "../../providers/transitional-sync-provider";

interface LeaveTeamDialogProps {
	teamId: string;
	teamName: string;
}

export function LeaveTeamDialog({ teamId, teamName }: LeaveTeamDialogProps) {
	const [isLeaving, setIsLeaving] = useState(false);
	const client = useRuntimeClient();
	const session = useRuntimeSession();
	const invalidator = useQueryInvalidator();
	const { m } = useI18n();

	// Leaving ends the Session, so this component is usually gone before the answer arrives. The
	// request is not tied to it, or the person would never learn that it worked.
	const handleLeave = async () => {
		if (session.state !== "unlocked" || !session.accountId) return;
		setIsLeaving(true);
		try {
			await client.leaveTeam({ accountId: session.accountId, teamId });
			toast.success(m.team_leave_dialog_toast_left());
		} catch (error) {
			toast.error(
				isConnectionRequired(error)
					? m.server_command_offline()
					: m.team_leave_dialog_toast_leave_failed(),
			);
		} finally {
			setIsLeaving(false);
			await invalidator.invalidateTeam();
		}
	};

	return (
		<ConfirmDialog
			trigger={
				<Button variant="outline">
					<LogOut className="mr-2 h-4 w-4" />
					{m.team_leave_dialog_trigger()}
				</Button>
			}
			title={m.team_leave_dialog_title()}
			description={m.team_leave_dialog_description({ teamName })}
			cancelLabel={m.team_common_action_cancel()}
			confirmLabel={
				isLeaving
					? m.team_leave_dialog_action_leaving()
					: m.team_leave_dialog_action_confirm()
			}
			onConfirm={handleLeave}
			busy={isLeaving}
			destructive
		/>
	);
}

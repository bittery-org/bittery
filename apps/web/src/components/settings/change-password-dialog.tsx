import {
	Button,
	Dialog,
	DialogContent,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
	DialogTrigger,
	Input,
	Label,
	toast,
} from "@bittery/ui";
import { IconKey as Key } from "@bittery/ui/icons";
import { type FormEvent, useState } from "react";
import { AuthNotice } from "@/components/auth-notice";
import { SecretInput } from "@/components/secret-input";
import { useI18n } from "@/providers/i18n-provider";
import { useCredentialChange } from "./use-credential-change";

export function ChangePasswordDialog({
	accountId,
	onChanged,
}: {
	accountId: string;
	onChanged: () => void;
}) {
	const { m } = useI18n();
	const [open, setOpen] = useState(false);
	const [currentPassword, setCurrentPassword] = useState("");
	const [newPassword, setNewPassword] = useState("");
	const [confirmPassword, setConfirmPassword] = useState("");
	const { change, isChanging, notice, clearNotice } = useCredentialChange(
		{
			changed: m.settings_change_password_dialog_toast_changed(),
			refused: m.settings_change_password_dialog_toast_change_failed(),
			unknown: m.settings_change_password_dialog_unknown(),
		},
		onChanged,
	);

	const handleOpenChange = (nextOpen: boolean) => {
		if (isChanging) return;
		setOpen(nextOpen);
		setCurrentPassword("");
		setNewPassword("");
		setConfirmPassword("");
		clearNotice();
	};

	const handleSubmit = async (event: FormEvent) => {
		event.preventDefault();
		if (newPassword !== confirmPassword) {
			toast.error(m.settings_change_password_dialog_toast_password_mismatch());
			return;
		}
		const isChanged = await change({
			accountId,
			currentMasterPassword: currentPassword,
			change: { type: "masterPassword", newMasterPassword: newPassword },
		});
		if (isChanged) handleOpenChange(false);
	};

	return (
		<Dialog open={open} onOpenChange={handleOpenChange}>
			<DialogTrigger asChild>
				<Button variant="outline">
					<Key className="mr-2 h-4 w-4" />
					{m.settings_change_password_dialog_trigger()}
				</Button>
			</DialogTrigger>
			<DialogContent data-testid="change-password-dialog">
				<form onSubmit={handleSubmit}>
					<DialogHeader>
						<DialogTitle>
							{m.settings_change_password_dialog_title()}
						</DialogTitle>
						<DialogDescription>
							{m.settings_change_password_dialog_description()}
						</DialogDescription>
					</DialogHeader>
					<div className="grid gap-4 py-4">
						<div className="grid gap-2">
							<Label htmlFor="currentPassword">
								{m.settings_change_password_dialog_field_current_password()}
							</Label>
							<SecretInput
								id="currentPassword"
								label={m.settings_change_password_dialog_field_current_password()}
								className="h-8"
								value={currentPassword}
								onChange={(e) => setCurrentPassword(e.target.value)}
								placeholder={m.settings_change_password_dialog_placeholder_current_password()}
								autoFocus
								required
							/>
						</div>
						<div className="grid gap-2">
							<Label htmlFor="newPassword">
								{m.settings_change_password_dialog_field_new_password()}
							</Label>
							<SecretInput
								id="newPassword"
								label={m.settings_change_password_dialog_field_new_password()}
								className="h-8"
								value={newPassword}
								onChange={(e) => setNewPassword(e.target.value)}
								placeholder={m.settings_change_password_dialog_placeholder_new_password()}
								minLength={8}
								required
							/>
							<p className="text-muted-foreground text-xs">
								{m.settings_change_password_dialog_hint_password_min_length()}
							</p>
						</div>
						<div className="grid gap-2">
							<Label htmlFor="confirmPassword">
								{m.settings_change_password_dialog_field_confirm_new_password()}
							</Label>
							<Input
								id="confirmPassword"
								type="password"
								value={confirmPassword}
								onChange={(e) => setConfirmPassword(e.target.value)}
								placeholder={m.settings_change_password_dialog_placeholder_confirm_new_password()}
								required
							/>
						</div>
						{notice && <AuthNotice>{notice}</AuthNotice>}
					</div>
					<div className="mb-4 rounded-lg border border-amber-200 bg-amber-50 p-3 dark:border-amber-900 dark:bg-amber-950/30">
						<p className="text-amber-700 text-xs dark:text-amber-300">
							<strong>{m.settings_common_warning()}</strong>{" "}
							{m.settings_common_recovery_key_ends()}
						</p>
					</div>
					<DialogFooter>
						<Button
							type="button"
							variant="outline"
							onClick={() => handleOpenChange(false)}
						>
							{m.settings_common_action_cancel()}
						</Button>
						<Button type="submit" disabled={isChanging}>
							{isChanging
								? m.settings_change_password_dialog_action_changing()
								: m.settings_change_password_dialog_action_submit()}
						</Button>
					</DialogFooter>
				</form>
			</DialogContent>
		</Dialog>
	);
}

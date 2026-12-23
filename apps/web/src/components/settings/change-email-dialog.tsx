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
import { IconMail as Mail } from "@bittery/ui/icons";
import { type FormEvent, useState } from "react";
import { AuthNotice } from "@/components/auth-notice";
import { SecretInput } from "@/components/secret-input";
import { useI18n } from "@/providers/i18n-provider";
import { useCredentialChange } from "./use-credential-change";

export function ChangeEmailDialog({
	accountId,
	currentEmail,
	onChanged,
}: {
	accountId: string;
	currentEmail: string;
	onChanged: () => void;
}) {
	const { m } = useI18n();
	const [open, setOpen] = useState(false);
	const [newEmail, setNewEmail] = useState("");
	const [confirmEmail, setConfirmEmail] = useState("");
	const [currentPassword, setCurrentPassword] = useState("");
	const { change, isChanging, notice, clearNotice } = useCredentialChange(
		{
			changed: m.settings_change_email_dialog_toast_updated(),
			refused: m.settings_change_email_dialog_toast_update_failed(),
			unknown: m.settings_change_email_dialog_unknown(),
		},
		onChanged,
	);

	const handleOpenChange = (nextOpen: boolean) => {
		if (isChanging) return;
		setOpen(nextOpen);
		setNewEmail("");
		setConfirmEmail("");
		setCurrentPassword("");
		clearNotice();
	};

	const handleSubmit = async (event: FormEvent) => {
		event.preventDefault();
		if (newEmail !== confirmEmail) {
			toast.error(m.settings_change_email_dialog_toast_email_mismatch());
			return;
		}
		if (newEmail.toLowerCase() === currentEmail.toLowerCase()) {
			toast.error(m.settings_change_email_dialog_toast_email_must_differ());
			return;
		}
		const isChanged = await change({
			accountId,
			currentMasterPassword: currentPassword,
			change: { type: "email", newEmail },
		});
		if (isChanged) handleOpenChange(false);
	};

	return (
		<Dialog open={open} onOpenChange={handleOpenChange}>
			<DialogTrigger asChild>
				<Button variant="outline">
					<Mail className="mr-2 h-4 w-4" />
					{m.settings_change_email_dialog_trigger()}
				</Button>
			</DialogTrigger>
			<DialogContent>
				<form onSubmit={handleSubmit}>
					<DialogHeader>
						<DialogTitle>{m.settings_change_email_dialog_title()}</DialogTitle>
						<DialogDescription>
							{m.settings_change_email_dialog_description()}
						</DialogDescription>
					</DialogHeader>
					<div className="grid gap-4 py-4">
						<div className="grid gap-2">
							<Label htmlFor="currentEmail">
								{m.settings_change_email_dialog_field_current_email()}
							</Label>
							<Input
								id="currentEmail"
								value={currentEmail}
								disabled
								className="bg-muted"
							/>
						</div>
						<div className="grid gap-2">
							<Label htmlFor="newEmail">
								{m.settings_change_email_dialog_field_new_email()}
							</Label>
							<Input
								id="newEmail"
								type="email"
								value={newEmail}
								onChange={(e) => setNewEmail(e.target.value)}
								placeholder={m.settings_change_email_dialog_placeholder_new_email()}
								autoFocus
								required
							/>
						</div>
						<div className="grid gap-2">
							<Label htmlFor="confirmEmail">
								{m.settings_change_email_dialog_field_confirm_new_email()}
							</Label>
							<Input
								id="confirmEmail"
								type="email"
								value={confirmEmail}
								onChange={(e) => setConfirmEmail(e.target.value)}
								placeholder={m.settings_change_email_dialog_placeholder_confirm_new_email()}
								required
							/>
						</div>
						<div className="grid gap-2">
							<Label htmlFor="emailChangePassword">
								{m.settings_change_email_dialog_field_password()}
							</Label>
							<SecretInput
								label={m.settings_change_email_dialog_field_password()}
								id="emailChangePassword"
								className="h-8"
								value={currentPassword}
								onChange={(e) => setCurrentPassword(e.target.value)}
								placeholder={m.settings_change_email_dialog_placeholder_password()}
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
								? m.settings_change_email_dialog_action_updating()
								: m.settings_change_email_dialog_action_submit()}
						</Button>
					</DialogFooter>
				</form>
			</DialogContent>
		</Dialog>
	);
}

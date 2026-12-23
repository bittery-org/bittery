import { errorText } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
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
	const runtime = useRuntimeClient();
	const [open, setOpen] = useState(false);
	const [newEmail, setNewEmail] = useState("");
	const [confirmEmail, setConfirmEmail] = useState("");
	const [currentPassword, setCurrentPassword] = useState("");
	const [code, setCode] = useState("");
	/** The code is on its way to `newEmail`, and the change waits for it. */
	const [codeSent, setCodeSent] = useState(false);
	const [isPreparing, setIsPreparing] = useState(false);
	const { change, isChanging, notice, clearNotice } = useCredentialChange(
		{
			changed: m.settings_change_email_dialog_toast_updated(),
			refused: codeSent
				? m.auth_recover_toast_code_invalid_or_expired()
				: m.settings_change_email_dialog_toast_update_failed(),
			unknown: m.settings_change_email_dialog_unknown(),
		},
		onChanged,
	);

	const isBusy = isPreparing || isChanging;

	const handleOpenChange = (nextOpen: boolean) => {
		if (isBusy) return;
		setOpen(nextOpen);
		setNewEmail("");
		setConfirmEmail("");
		setCurrentPassword("");
		setCode("");
		setCodeSent(false);
		clearNotice();
	};

	/** Answers whether the change has to wait for a code, or `null` if nobody could be asked. */
	const requestCode = async () => {
		setIsPreparing(true);
		try {
			return await runtime.prepareEmailChange({
				accountId,
				currentMasterPassword: currentPassword,
				newEmail,
			});
		} catch (error) {
			toast.error(errorText(error, m.auth_recover_toast_request_code_failed()));
			return null;
		} finally {
			setIsPreparing(false);
		}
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
		if (!codeSent) {
			const codeRequired = await requestCode();
			if (codeRequired === null) return;
			if (codeRequired) {
				setCode("");
				setCodeSent(true);
				return;
			}
		}
		const isChanged = await change({
			accountId,
			currentMasterPassword: currentPassword,
			change: { type: "email", newEmail, code: codeSent ? code : null },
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
								disabled={codeSent}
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
								disabled={codeSent}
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
						{codeSent && (
							<div className="grid gap-2">
								<Label htmlFor="emailChangeCode">
									{m.auth_recover_form_code_label()}
								</Label>
								<Input
									id="emailChangeCode"
									inputMode="numeric"
									autoComplete="one-time-code"
									maxLength={6}
									pattern="[0-9]{6}"
									value={code}
									onChange={(e) =>
										setCode(e.target.value.replace(/\D/g, "").slice(0, 6))
									}
									placeholder={m.auth_recover_form_code_placeholder()}
									autoFocus
									required
								/>
								<p className="text-muted-foreground text-xs">
									{m.settings_change_email_dialog_code_sent({
										email: newEmail,
									})}
								</p>
							</div>
						)}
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
						{codeSent && (
							<Button
								type="button"
								variant="outline"
								disabled={isBusy}
								onClick={() => setCodeSent(false)}
							>
								{m.auth_recover_button_back()}
							</Button>
						)}
						<Button type="submit" disabled={isBusy}>
							{isPreparing
								? m.auth_recover_button_sending_code()
								: isChanging
									? m.settings_change_email_dialog_action_updating()
									: m.settings_change_email_dialog_action_submit()}
						</Button>
					</DialogFooter>
				</form>
			</DialogContent>
		</Dialog>
	);
}

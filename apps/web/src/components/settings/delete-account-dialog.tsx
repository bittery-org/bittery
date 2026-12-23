import {
	errorText,
	mayHaveBeenApplied,
} from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import {
	AlertDialog,
	AlertDialogCancel,
	AlertDialogContent,
	AlertDialogDescription,
	AlertDialogFooter,
	AlertDialogHeader,
	AlertDialogTitle,
	AlertDialogTrigger,
	Button,
	Input,
	Label,
	toast,
} from "@bittery/ui";
import { IconTrash as Trash2 } from "@bittery/ui/icons";
import { useQueryClient } from "@tanstack/react-query";
import { useNavigate } from "@tanstack/react-router";
import { useState } from "react";
import { AuthNotice } from "@/components/auth-notice";
import { SecretInput } from "@/components/secret-input";
import {
	type AccountLeftovers,
	leftoverLabel,
	removeAccountFromDevice,
} from "@/lib/account-removal";
import type {
	SettingsDeletionGestureEvent,
	SettingsDeletionTarget,
} from "@/lib/settings-runtime-identity";
import { useI18n } from "@/providers/i18n-provider";

/**
 * Core deletes the Account at the Server and then on this Device. When something is left here, the
 * dialog says what and repeats only that part, also after it was closed and opened again.
 */
export function DeleteAccountDialog({
	target,
	onGestureEvent,
}: {
	target: SettingsDeletionTarget;
	onGestureEvent: (event: SettingsDeletionGestureEvent) => void;
}) {
	const { m } = useI18n();
	const runtimeClient = useRuntimeClient();
	const queryClient = useQueryClient();
	const navigate = useNavigate();
	const [open, setOpen] = useState(false);
	const [confirmEmail, setConfirmEmail] = useState("");
	const [confirmText, setConfirmText] = useState("");
	const [password, setPassword] = useState("");
	const [notice, setNotice] = useState<string | null>(null);
	const [busy, setBusy] = useState(false);
	const [leftovers, setLeftovers] = useState<AccountLeftovers | null>(null);
	const confirmPhrase = m.settings_delete_account_dialog_confirm_phrase();

	const settle = async (left: AccountLeftovers | null) => {
		setLeftovers(left);
		if (left !== null) {
			toast.error(m.settings_delete_account_dialog_incomplete_title());
			return;
		}
		setOpen(false);
		// The cache holds decrypted Items of an Account that no longer exists.
		queryClient.clear();
		onGestureEvent({ type: "terminal" });
		toast.success(m.settings_delete_account_dialog_toast_deleted());
		await navigate({ to: "/" });
	};

	const deleteAccount = async () => {
		setNotice(null);
		const accountId = target.runtimeAccountId;
		try {
			const outcome = await runtimeClient.deleteAccount({
				accountId,
				masterPassword: password,
				confirmEmail,
			});
			if (outcome.type === "deleted") {
				const areas = outcome.failures ?? [];
				if (areas.length === 0) runtimeClient.selectAccount(null);
				await settle(areas.length === 0 ? null : { accountId, areas });
				return;
			}
			toast.error(
				outcome.type === "blocked"
					? m.settings_delete_account_dialog_toast_blocked()
					: m.settings_delete_account_dialog_toast_email_mismatch(),
			);
		} catch (error) {
			if (mayHaveBeenApplied(error))
				setNotice(m.settings_delete_account_dialog_unknown());
			else
				toast.error(
					errorText(
						error,
						m.settings_delete_account_dialog_toast_delete_failed(),
					),
				);
		}
	};

	const confirm = async () => {
		setBusy(true);
		if (leftovers === null) await deleteAccount();
		else
			await settle(
				await removeAccountFromDevice(runtimeClient, leftovers.accountId),
			);
		setBusy(false);
	};

	const confirmed =
		confirmEmail.toLowerCase() === target.email.toLowerCase() &&
		confirmText === confirmPhrase &&
		password !== "";

	const handleOpenChange = (nextOpen: boolean) => {
		if (busy) return;
		setOpen(nextOpen);
		setConfirmEmail("");
		setConfirmText("");
		setPassword("");
		setNotice(null);
		if (nextOpen) {
			onGestureEvent({ type: "started", target });
		} else {
			onGestureEvent({
				type: leftovers === null ? "canceled" : "incompleteDismissed",
			});
		}
	};

	return (
		<AlertDialog open={open} onOpenChange={handleOpenChange}>
			<AlertDialogTrigger asChild>
				<Button variant="destructive">
					<Trash2 className="mr-2 h-4 w-4" />
					{m.settings_delete_account_dialog_trigger()}
				</Button>
			</AlertDialogTrigger>
			<AlertDialogContent
				data-testid="delete-account-dialog"
				data-account-id={target.runtimeAccountId}
				data-account-email={target.email}
				onEscapeKeyDown={(event) => {
					if (busy) event.preventDefault();
				}}
			>
				<AlertDialogHeader>
					<AlertDialogTitle>
						{leftovers
							? m.settings_delete_account_dialog_incomplete_title()
							: m.settings_delete_account_dialog_title()}
					</AlertDialogTitle>
					<AlertDialogDescription asChild>
						{leftovers ? (
							<p>{m.settings_delete_account_dialog_incomplete_local()}</p>
						) : (
							<div className="space-y-3">
								<p>
									{m.settings_delete_account_dialog_description_prefix()}{" "}
									<strong>
										{m.settings_delete_account_dialog_description_permanent()}
									</strong>
									. {m.settings_delete_account_dialog_description_suffix()}
								</p>
								<ul className="list-inside list-disc space-y-1 text-sm">
									<li>
										{m.settings_delete_account_dialog_list_remove_vaults()}
									</li>
									<li>
										{m.settings_delete_account_dialog_list_delete_sessions()}
									</li>
									<li>
										{m.settings_delete_account_dialog_list_erase_account()}
									</li>
								</ul>
							</div>
						)}
					</AlertDialogDescription>
				</AlertDialogHeader>
				{leftovers && leftovers.areas.length > 0 ? (
					<ul
						className="list-disc space-y-1 pl-5 text-muted-foreground text-sm"
						data-testid="delete-account-incomplete-areas"
					>
						{leftovers.areas.map((area) => (
							<li key={area}>{leftoverLabel(area, m)}</li>
						))}
					</ul>
				) : null}
				{leftovers === null ? (
					<div className="grid gap-4 py-4">
						<div className="grid gap-2">
							<Label htmlFor="confirmEmail">
								{m.settings_delete_account_dialog_field_email_label()}{" "}
								<span className="font-mono text-muted-foreground">
									{target.email}
								</span>
							</Label>
							<Input
								id="confirmEmail"
								type="email"
								value={confirmEmail}
								onChange={(e) => setConfirmEmail(e.target.value)}
								placeholder={m.settings_delete_account_dialog_placeholder_email()}
							/>
						</div>
						<div className="grid gap-2">
							<Label htmlFor="confirmText">
								{m.settings_delete_account_dialog_field_confirm_phrase_label()}{" "}
								<span className="font-mono font-semibold">{confirmPhrase}</span>{" "}
								{m.settings_delete_account_dialog_field_confirm_phrase_suffix()}
							</Label>
							<Input
								id="confirmText"
								value={confirmText}
								onChange={(e) => setConfirmText(e.target.value)}
								placeholder={confirmPhrase}
							/>
						</div>
						<div className="grid gap-2">
							<Label htmlFor="deletePassword">
								{m.settings_delete_account_dialog_field_password()}
							</Label>
							<SecretInput
								label={m.settings_delete_account_dialog_field_password()}
								id="deletePassword"
								className="h-8"
								value={password}
								onChange={(e) => setPassword(e.target.value)}
							/>
						</div>
						{notice && <AuthNotice>{notice}</AuthNotice>}
					</div>
				) : null}
				<AlertDialogFooter>
					<AlertDialogCancel
						disabled={busy}
						data-testid="delete-account-cancel"
					>
						{leftovers
							? m.settings_delete_account_dialog_incomplete_close()
							: m.settings_common_action_cancel()}
					</AlertDialogCancel>
					<Button
						variant="destructive"
						onClick={() => void confirm()}
						disabled={busy || (leftovers === null && !confirmed)}
						data-testid="delete-account-confirm"
					>
						{busy
							? m.settings_delete_account_dialog_action_deleting()
							: leftovers
								? m.settings_delete_account_dialog_incomplete_retry()
								: m.settings_delete_account_dialog_action_submit()}
					</Button>
				</AlertDialogFooter>
			</AlertDialogContent>
		</AlertDialog>
	);
}

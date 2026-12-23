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
	type AccountRemovalDeps,
	type AccountRemovalIncomplete,
	type AccountRemovalResult,
	clearBrowserStoredDataOnly,
	removeAccountFromDevice,
	retryCannotFinish,
} from "@/lib/account-removal";
import type {
	SettingsDeletionGestureEvent,
	SettingsDeletionTarget,
} from "@/lib/settings-runtime-identity";
import {
	clearActiveAccountData,
	forgetWebAccountId,
	getTransitionalAccountId,
} from "@/lib/storage";
import { getTeardownAreaLabel } from "@/lib/teardown-areas";
import { useAccountRuntime } from "@/providers/account-runtime-provider";
import { useI18n } from "@/providers/i18n-provider";

type DeletionState =
	| { readonly phase: "confirming" }
	| { readonly phase: "deleting" }
	/** The Server has deleted the Account, but something of it is still on this device. */
	| {
			readonly phase: "incomplete";
			readonly report: AccountRemovalIncomplete;
			readonly running: "retry" | "clearBrowserData" | null;
	  }
	| { readonly phase: "browserDataCleared" };

const CONFIRMING: DeletionState = { phase: "confirming" };

/**
 * Core deletes the Account at the Server and then removes it from this device. What stays here is the
 * data of this browser that Core does not own, and saying honestly what is left.
 *
 * The state outlives a closed dialog, so that a report is still there when it is opened again.
 */
export function DeleteAccountDialog({
	target,
	onGestureEvent,
}: {
	target: SettingsDeletionTarget;
	onGestureEvent: (event: SettingsDeletionGestureEvent) => void;
}) {
	const { m } = useI18n();
	const { manager } = useAccountRuntime();
	const runtimeClient = useRuntimeClient();
	const queryClient = useQueryClient();
	const navigate = useNavigate();
	const [open, setOpen] = useState(false);
	const [confirmEmail, setConfirmEmail] = useState("");
	const [confirmText, setConfirmText] = useState("");
	const [password, setPassword] = useState("");
	const [notice, setNotice] = useState<string | null>(null);
	const [deletion, setDeletion] = useState<DeletionState>(CONFIRMING);
	const confirmPhrase = m.settings_delete_account_dialog_confirm_phrase();

	const removalDeps: AccountRemovalDeps = {
		resolveRuntimeAccountId: () => target.runtimeAccountId,
		resolveTransitionalAccountId: getTransitionalAccountId,
		removeAccount: (accountId) => runtimeClient.removeAccount(accountId),
		selectAccount: (accountId) => runtimeClient.selectAccount(accountId),
		clearTransitionalAccountData: (accountId) =>
			clearActiveAccountData(accountId, () => manager.refresh()),
		forgetTransitionalAccountId: forgetWebAccountId,
	};

	const settleRemoval = async (
		result: AccountRemovalResult,
		failureText: string,
	) => {
		if (result.status === "incomplete") {
			setDeletion({ phase: "incomplete", report: result, running: null });
			toast.error(failureText);
			return;
		}
		// The cache holds decrypted Items of an Account that no longer exists.
		queryClient.clear();
		if (result.status === "browserDataCleared") {
			setDeletion({ phase: "browserDataCleared" });
			return;
		}
		setOpen(false);
		setDeletion(CONFIRMING);
		onGestureEvent({ type: "terminal" });
		toast.success(m.settings_delete_account_dialog_toast_deleted());
		try {
			await navigate({ to: "/" });
		} catch {
			window.location.assign("/");
		}
	};

	const deleteAccount = async () => {
		setNotice(null);
		setDeletion({ phase: "deleting" });
		try {
			const outcome = await runtimeClient.deleteAccount({
				accountId: target.runtimeAccountId,
				masterPassword: password,
				confirmEmail,
			});
			if (outcome.type === "deleted") {
				const failures = outcome.failures ?? [];
				const removed = await removeAccountFromDevice(null, {
					...removalDeps,
					// Core has done this part already.
					removeAccount: async (accountId) => ({
						scope: { type: "account", accountId },
						status: failures.length === 0 ? "complete" : "incomplete",
						failures,
					}),
				});
				await settleRemoval(
					removed,
					m.settings_delete_account_dialog_incomplete_title(),
				);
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
		setDeletion(CONFIRMING);
	};

	const retryRemoval = async (report: AccountRemovalIncomplete) => {
		setDeletion({ phase: "incomplete", report, running: "retry" });
		await settleRemoval(
			await removeAccountFromDevice(report, removalDeps),
			m.settings_delete_account_dialog_incomplete_title(),
		);
	};

	const clearBrowserData = async (report: AccountRemovalIncomplete) => {
		setDeletion({ phase: "incomplete", report, running: "clearBrowserData" });
		await settleRemoval(
			await clearBrowserStoredDataOnly(report, removalDeps),
			m.settings_delete_account_dialog_toast_clear_browser_data_failed(),
		);
	};

	const report = deletion.phase === "incomplete" ? deletion.report : null;
	const running = deletion.phase === "incomplete" ? deletion.running : null;
	const busy = deletion.phase === "deleting" || running !== null;
	const cleared = deletion.phase === "browserDataCleared";
	const isConfirming = report === null && !cleared;
	// For the rest of this page load a retry cannot reach what is left, so none is offered.
	const stranded = report !== null && retryCannotFinish(report);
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
		} else if (report !== null) {
			onGestureEvent({ type: "incompleteDismissed" });
		} else {
			setDeletion(CONFIRMING);
			onGestureEvent({ type: cleared ? "terminal" : "canceled" });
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
				data-teardown-status={cleared ? "browserDataCleared" : undefined}
				onEscapeKeyDown={(event) => {
					if (busy) event.preventDefault();
				}}
			>
				<AlertDialogHeader>
					<AlertDialogTitle>
						{cleared
							? m.settings_delete_account_dialog_browser_cleared_title()
							: report
								? m.settings_delete_account_dialog_incomplete_title()
								: m.settings_delete_account_dialog_title()}
					</AlertDialogTitle>
					<AlertDialogDescription asChild>
						{cleared ? (
							<p>
								{m.settings_delete_account_dialog_browser_cleared_description()}
							</p>
						) : report ? (
							<p>
								{stranded
									? m.settings_delete_account_dialog_stranded_local()
									: m.settings_delete_account_dialog_incomplete_local()}
							</p>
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
				{report && report.areas.length > 0 ? (
					<ul
						className="list-disc space-y-1 pl-5 text-muted-foreground text-sm"
						data-testid="delete-account-incomplete-areas"
					>
						{report.areas.map((area) => (
							<li key={area}>{getTeardownAreaLabel(area, m)}</li>
						))}
					</ul>
				) : null}
				{report?.canClearBrowserDataOnly ? (
					<div className="space-y-2 rounded-md border border-border/60 p-3">
						<p className="text-muted-foreground text-sm">
							{m.settings_delete_account_dialog_clear_browser_data_hint()}
						</p>
						<Button
							variant="outline"
							size="sm"
							onClick={() => void clearBrowserData(report)}
							disabled={busy}
							data-testid="delete-account-clear-browser-data"
						>
							{running === "clearBrowserData"
								? m.settings_delete_account_dialog_clear_browser_data_busy()
								: m.settings_delete_account_dialog_clear_browser_data()}
						</Button>
					</div>
				) : null}
				{isConfirming ? (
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
						{cleared
							? m.settings_delete_account_dialog_browser_cleared_close()
							: report
								? m.settings_delete_account_dialog_incomplete_close()
								: m.settings_common_action_cancel()}
					</AlertDialogCancel>
					{cleared || stranded ? null : (
						<Button
							variant="destructive"
							onClick={() =>
								void (report ? retryRemoval(report) : deleteAccount())
							}
							disabled={busy || (isConfirming && !confirmed)}
							data-testid="delete-account-confirm"
						>
							{busy
								? m.settings_delete_account_dialog_action_deleting()
								: report
									? m.settings_delete_account_dialog_incomplete_retry()
									: m.settings_delete_account_dialog_action_submit()}
						</Button>
					)}
				</AlertDialogFooter>
			</AlertDialogContent>
		</AlertDialog>
	);
}

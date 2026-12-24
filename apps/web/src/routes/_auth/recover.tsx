import { transportErrorCode } from "@bittery/client-runtime/client";
import {
	errorText,
	mayHaveBeenApplied,
} from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { m as messages } from "@bittery/i18n/paraglide/messages";
import {
	createApiClientForServer,
	getDefaultServerUrl,
} from "@bittery/shared/api-client-factory";
import { isRemoteHttpServer } from "@bittery/shared/server-transport-policy";
import { Button, cn, copyWithToast, Input, Label, toast } from "@bittery/ui";
import {
	IconCheck as Check,
	IconCopy as Copy,
	IconClipboardPaste as Download,
	IconLoaderCircle as Loader2,
} from "@bittery/ui/icons";
import { createFileRoute, useNavigate } from "@tanstack/react-router";
import {
	type FormEvent,
	Fragment,
	type ReactNode,
	useEffect,
	useState,
} from "react";
import { AuthNotice } from "@/components/auth-notice";
import { InsecureTransportConfirmation } from "@/components/insecure-transport-confirmation";
import { SecretInput } from "@/components/secret-input";
import { useServerSendsMail } from "@/hooks/use-server-sends-mail";
import { downloadRecoveryKit } from "@/lib/recovery-kit";
import { useI18n } from "@/providers/i18n-provider";

const STEPS = ["email", "code", "recoveryKey", "password"] as const;
type RecoveryStep = (typeof STEPS)[number];

/** Finds a typing error before the next step. Whether the key is right is for Core to say. */
const RECOVERY_KEY = /^R1(-[A-Z2-7]{6}){2}(-[A-Z2-7]{5}){5}$/;

export const Route = createFileRoute("/_auth/recover")({
	component: RecoverRouteComponent,
	head: () => ({
		meta: [{ title: messages.auth_recover_meta_title() }],
	}),
});

function RecoverRouteComponent() {
	const { m } = useI18n();
	const navigate = useNavigate();
	const runtimeClient = useRuntimeClient();
	const serverUrl = getDefaultServerUrl();
	const requiresInsecureTransportConfirmation = isRemoteHttpServer(serverUrl);
	const [insecureTransportConfirmed, setInsecureTransportConfirmed] =
		useState(false);

	const sendsMail = useServerSendsMail();
	const [step, setStep] = useState<RecoveryStep>("email");
	const [email, setEmail] = useState("");
	const [code, setCode] = useState("");
	const [recoveryKey, setRecoveryKey] = useState("");
	const [newPassword, setNewPassword] = useState("");
	const [confirmPassword, setConfirmPassword] = useState("");
	const [isSubmitting, setIsSubmitting] = useState(false);
	/** How the last recovery ended without new credentials that this page could show. */
	const [ended, setEnded] = useState<"notChanged" | "outcomeUnknown" | null>(
		null,
	);
	const [recovered, setRecovered] = useState<{
		secretKey: string;
		opened: boolean;
	} | null>(null);

	// Core keeps the proof of the email address until the recovery ends, or this page is left.
	useEffect(
		() => () => {
			void runtimeClient.discardAccountSetup().catch(() => undefined);
		},
		[runtimeClient],
	);

	/** One step of the form. `refused` is the text for a refusal the action does not explain itself. */
	const submit =
		(action: () => Promise<void>, refused?: string) =>
		async (event: FormEvent) => {
			event.preventDefault();
			setIsSubmitting(true);
			try {
				await action();
			} catch (error) {
				toast.error(errorText(error, refused));
			} finally {
				setIsSubmitting(false);
			}
		};

	const requestCode = submit(async () => {
		if (!email.trim()) {
			toast.error(m.auth_recover_toast_email_required());
			return;
		}
		if (requiresInsecureTransportConfirmation && !insecureTransportConfirmed) {
			toast.error(m.auth_insecure_http_confirmation_required());
			return;
		}
		await createApiClientForServer(serverUrl, undefined, {
			insecureTransportConfirmed,
			clientPlatform: "web",
		}).auth.requestRecoveryVerification({ email: email.trim() });
		toast.success(m.auth_recover_toast_code_requested());
		setEnded(null);
		setCode("");
		setStep("code");
	}, m.auth_recover_toast_request_code_failed());

	const verifyCode = submit(async () => {
		if (code.length !== 6) {
			toast.error(m.auth_recover_toast_code_length_invalid());
			return;
		}
		const accepted = await runtimeClient.verifyRecovery({
			serverUrl,
			insecureTransportConfirmed,
			email: email.trim(),
			code,
		});
		if (!accepted) {
			toast.error(m.auth_recover_toast_code_invalid_or_expired());
			return;
		}
		setStep("recoveryKey");
	}, m.auth_recover_toast_code_invalid_or_expired());

	const checkRecoveryKey = submit(async () => {
		if (!RECOVERY_KEY.test(recoveryKey.trim())) {
			toast.error(m.auth_recover_toast_recovery_key_invalid());
			return;
		}
		setStep("password");
	});

	const resetPassword = async () => {
		if (newPassword.length < 8) {
			toast.error(m.auth_recover_toast_password_too_short());
			return;
		}
		if (newPassword !== confirmPassword) {
			toast.error(m.auth_recover_toast_password_mismatch());
			return;
		}
		try {
			const answer = await runtimeClient.recoverAccount({
				recoveryKey: recoveryKey.trim(),
				newMasterPassword: newPassword,
			});
			if (answer.type === "recoveryKeyRejected") {
				toast.error(m.auth_recover_toast_recovery_key_rejected());
				setStep("recoveryKey");
				return;
			}
			setRecovered({
				secretKey: answer.secretKey,
				opened: answer.accountId !== null,
			});
			if (answer.accountId === null)
				toast.warning(m.auth_recover_toast_session_setup_failed());
			else toast.success(m.auth_recover_toast_reset_success());
		} catch (error) {
			const code = transportErrorCode(error);
			if (code === "RATE_LIMITED") {
				toast.error(errorText(error));
				return;
			}
			if (code === "CONNECTION_REQUIRED" || code === "RETRYABLE_TRANSPORT") {
				toast.error(m.auth_recover_toast_connection_failed());
				return;
			}
			setEnded(mayHaveBeenApplied(error) ? "outcomeUnknown" : "notChanged");
			setStep("email");
		}
	};

	return (
		<div className="w-full">
			<div className="text-center">
				<h1 className="font-semibold text-2xl tracking-tight">
					{m.auth_recover_header_title()}
				</h1>
				<p className="mx-auto mt-2 max-w-80 text-muted-foreground text-sm">
					{m.auth_recover_header_description()}
				</p>
			</div>

			{recovered ? (
				<div className="mt-6">
					<NewSecretKey
						secretKey={recovered.secretKey}
						recoveryKey={recoveryKey.trim()}
						onContinue={() =>
							navigate({ to: recovered.opened ? "/home" : "/login" })
						}
					/>
				</div>
			) : (
				<div className="mt-6">
					{sendsMail === false ? (
						<AuthNotice>{m.auth_recover_no_mail()}</AuthNotice>
					) : (
						<StepIndicator current={STEPS.indexOf(step) + 1} />
					)}

					{step === "email" && sendsMail !== false && (
						<form onSubmit={requestCode} className="space-y-3.5">
							{ended ? (
								<AuthNotice>
									{ended === "outcomeUnknown"
										? m.auth_recover_notice_outcome_unknown()
										: m.auth_recover_notice_not_changed()}
								</AuthNotice>
							) : null}
							<Field id="email" label={m.auth_recover_form_email_label()}>
								<Input
									id="email"
									type="email"
									placeholder={m.auth_recover_form_email_placeholder()}
									value={email}
									onChange={(e) => setEmail(e.target.value)}
									required
									className="h-10"
								/>
							</Field>
							{requiresInsecureTransportConfirmation ? (
								<InsecureTransportConfirmation
									id="recovery-insecure-http-confirmation"
									confirmed={insecureTransportConfirmed}
									onChange={setInsecureTransportConfirmed}
								/>
							) : null}
							<div className="pt-1">
								<Button
									type="submit"
									className="h-10 w-full font-medium shadow-sm"
									disabled={isSubmitting}
								>
									{isSubmitting ? (
										<Busy>{m.auth_recover_button_sending_code()}</Busy>
									) : (
										m.auth_recover_button_send_code()
									)}
								</Button>
							</div>
						</form>
					)}

					{step === "code" && (
						<form onSubmit={verifyCode} className="space-y-3.5">
							<div className="flex items-center gap-2 rounded-lg bg-muted/50 px-3 py-2">
								<span className="text-muted-foreground text-xs">
									{m.auth_recover_info_code_sent_to({ email })}
								</span>
							</div>
							<Field id="code" label={m.auth_recover_form_code_label()}>
								<Input
									id="code"
									type="text"
									inputMode="numeric"
									maxLength={6}
									placeholder={m.auth_recover_form_code_placeholder()}
									value={code}
									onChange={(e) =>
										setCode(e.target.value.replace(/\D/g, "").slice(0, 6))
									}
									required
									className="h-10 text-center font-mono text-lg tracking-[0.3em]"
								/>
							</Field>
							<BackAndSubmit
								onBack={() => setStep("email")}
								isSubmitting={isSubmitting}
								label={m.auth_recover_button_verify_code()}
								busyLabel={m.auth_recover_button_verifying_code()}
							/>
						</form>
					)}

					{step === "recoveryKey" && (
						<form onSubmit={checkRecoveryKey} className="space-y-3.5">
							<Field
								id="recoveryKey"
								label={m.auth_recover_form_recovery_key_label()}
							>
								<SecretInput
									id="recoveryKey"
									label={m.auth_recover_form_recovery_key_label()}
									placeholder={m.auth_recover_form_recovery_key_placeholder()}
									value={recoveryKey}
									onChange={(e) => setRecoveryKey(e.target.value.toUpperCase())}
									required
									className="font-mono"
								/>
							</Field>
							<p className="text-[11px] text-muted-foreground/70">
								{m.auth_recover_form_recovery_key_help()}
							</p>
							<BackAndSubmit
								onBack={() => setStep("code")}
								isSubmitting={isSubmitting}
								label={m.auth_recover_button_continue()}
								busyLabel={m.auth_recover_button_continue()}
							/>
						</form>
					)}

					{step === "password" && (
						<form onSubmit={submit(resetPassword)} className="space-y-3.5">
							<Field
								id="newPassword"
								label={m.auth_recover_form_password_new_label()}
							>
								<SecretInput
									id="newPassword"
									label={m.auth_recover_form_password_new_label()}
									value={newPassword}
									onChange={(e) => setNewPassword(e.target.value)}
									placeholder={m.auth_recover_form_password_new_placeholder()}
									required
								/>
							</Field>
							<Field
								id="confirmPassword"
								label={m.auth_recover_form_password_confirm_label()}
							>
								<SecretInput
									id="confirmPassword"
									label={m.auth_recover_form_password_confirm_label()}
									value={confirmPassword}
									onChange={(e) => setConfirmPassword(e.target.value)}
									placeholder={m.auth_recover_form_password_confirm_placeholder()}
									required
								/>
							</Field>
							<BackAndSubmit
								onBack={() => setStep("recoveryKey")}
								isSubmitting={isSubmitting}
								label={m.auth_recover_button_reset_password()}
								busyLabel={m.auth_recover_button_resetting_password()}
							/>
						</form>
					)}

					<div className="pt-6 text-center text-muted-foreground text-sm">
						{m.auth_recover_footer_remembered_password()}{" "}
						<button
							type="button"
							onClick={() => navigate({ to: "/login" })}
							className="font-medium text-primary underline-offset-4 hover:underline"
						>
							{m.auth_recover_footer_back_to_sign_in()}
						</button>
					</div>
				</div>
			)}
		</div>
	);
}

function StepIndicator({ current }: { current: number }) {
	return (
		<div className="mb-6 flex items-center">
			{[1, 2, 3, 4, 5].map((num) => (
				<Fragment key={num}>
					{num > 1 && (
						<div
							className={cn(
								"h-px flex-1 transition-colors",
								current >= num ? "bg-primary" : "bg-border",
							)}
						/>
					)}
					<div
						className={cn(
							"flex items-center justify-center rounded-full font-medium text-[10px] transition-all",
							current === num
								? "h-7 w-7 border-2 border-primary/50 bg-primary/10 text-primary"
								: current > num
									? "h-5 w-5 bg-primary text-primary-foreground"
									: "h-5 w-5 border border-border text-muted-foreground",
						)}
					>
						{current > num ? <Check size={10} /> : num}
					</div>
				</Fragment>
			))}
		</div>
	);
}

function Field({
	id,
	label,
	children,
}: {
	id: string;
	label: string;
	children: ReactNode;
}) {
	return (
		<div className="space-y-1.5">
			<Label htmlFor={id} className="font-medium text-xs">
				{label}
			</Label>
			{children}
		</div>
	);
}

function Busy({ children }: { children: ReactNode }) {
	return (
		<>
			<Loader2 size={16} className="mr-2 animate-spin" />
			{children}
		</>
	);
}

function BackAndSubmit({
	onBack,
	isSubmitting,
	label,
	busyLabel,
}: {
	onBack: () => void;
	isSubmitting: boolean;
	label: string;
	busyLabel: string;
}) {
	const { m } = useI18n();
	return (
		<div className="grid grid-cols-2 gap-2 pt-1">
			<Button
				type="button"
				variant="outline"
				onClick={onBack}
				disabled={isSubmitting}
			>
				{m.auth_recover_button_back()}
			</Button>
			<Button type="submit" className="shadow-sm" disabled={isSubmitting}>
				{isSubmitting ? <Busy>{busyLabel}</Busy> : label}
			</Button>
		</div>
	);
}

/** The only time the new Secret Key is shown. The way on opens once it is saved. */
function NewSecretKey({
	secretKey,
	recoveryKey,
	onContinue,
}: {
	secretKey: string;
	recoveryKey: string;
	onContinue: () => void;
}) {
	const { m } = useI18n();
	const [hasDownloadedKit, setHasDownloadedKit] = useState(false);
	const [hasCopiedKey, setHasCopiedKey] = useState(false);

	const downloadKit = async () => {
		const result = await downloadRecoveryKit({
			fileName: m.auth_recover_kit_file_name(),
			title: m.auth_recover_kit_title(),
			subtitle: m.auth_recover_kit_subtitle(),
			entries: [
				{
					label: m.auth_recover_kit_entry_secret_key_label(),
					value: secretKey,
					description: m.auth_recover_kit_entry_secret_key_description(),
				},
				{
					label: m.auth_recover_kit_entry_recovery_key_label(),
					value: recoveryKey,
					description: m.auth_recover_kit_entry_recovery_key_description(),
				},
			],
			cautions: [
				m.auth_recover_kit_caution_secret_key_changed(),
				m.auth_recover_kit_caution_store_offline(),
				m.auth_recover_kit_caution_avoid_shared(),
			],
			footerNote: m.auth_recover_kit_footer_note(),
			includeHandwrittenPasswordSection: true,
		});
		setHasDownloadedKit(true);
		toast.success(
			result === "pdf-downloaded"
				? m.auth_recover_toast_kit_pdf_downloaded()
				: m.auth_recover_toast_kit_text_downloaded(),
		);
	};

	const copySecretKey = async () => {
		const isCopied = await copyWithToast(
			secretKey,
			m.auth_recover_kit_entry_secret_key_label(),
			m,
		);
		if (!isCopied) return;
		setHasCopiedKey(true);
		setTimeout(() => setHasCopiedKey(false), 2000);
	};

	return (
		<div className="space-y-3.5">
			<div className="flex items-start gap-3 rounded-xl border border-amber-200/60 bg-amber-50/40 px-4 py-3.5 dark:border-amber-800/40 dark:bg-amber-950/20">
				<span className="flex h-8 w-8 shrink-0 items-center justify-center rounded-lg bg-amber-100 text-base dark:bg-amber-900/30">
					⚠️
				</span>
				<div>
					<p className="font-medium text-amber-900 text-sm leading-none dark:text-amber-100">
						{m.auth_recover_secret_key_banner_title()}
					</p>
					<p className="mt-1.5 text-[11px] text-amber-700/70 leading-snug dark:text-amber-300/60">
						{m.auth_recover_secret_key_banner_description()}
					</p>
				</div>
			</div>

			<div className="space-y-1.5">
				<Label className="font-medium text-xs">
					{m.auth_recover_secret_key_label()}
				</Label>
				<div className="flex items-center gap-2 rounded-lg bg-muted/50 px-3 py-2.5 font-mono text-sm">
					<span className="flex-1 select-all break-all">{secretKey}</span>
					<Button
						type="button"
						variant="ghost"
						size="icon"
						className="h-8 w-8 shrink-0"
						onClick={copySecretKey}
						aria-label={m.vaults_detail_items_detail_action_copy_field({
							label: m.auth_recover_kit_entry_secret_key_label(),
						})}
					>
						{hasCopiedKey ? <Check size={14} /> : <Copy size={14} />}
					</Button>
				</div>
			</div>

			<Button
				type="button"
				variant="outline"
				className="h-10 w-full"
				onClick={downloadKit}
			>
				<Download size={16} className="mr-2" />
				{m.auth_recover_button_download_kit()}
			</Button>

			<Button
				type="button"
				className="h-10 w-full font-medium shadow-sm"
				disabled={!hasDownloadedKit}
				onClick={onContinue}
			>
				{m.auth_recover_button_continue_to_vault()}
			</Button>

			{!hasDownloadedKit && (
				<p className="text-center text-[11px] text-muted-foreground/70">
					{m.auth_recover_secret_key_download_required()}
				</p>
			)}
		</div>
	);
}

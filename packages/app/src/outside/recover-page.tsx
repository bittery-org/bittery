import type { EmergencyKit } from "@bittery/client-runtime/client";
import { transportErrorCode } from "@bittery/client-runtime/client";
import {
	deriveActiveAccountDisplayIdentity,
	errorText,
	mayHaveBeenApplied,
} from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, Field, Input, Notice, toast } from "@bittery/ui";
import { IconCircleAlert, IconMail } from "@bittery/ui/icons";
import { Link, useNavigate } from "@tanstack/react-router";
import { useEffect, useState } from "react";
import { RECOVERY_KEY } from "../kit/keys";
import { KitPicture } from "../kit/kit-sheet";
import { useCheckKit } from "../kit/use-check-kit";
import { useServerSendsMail } from "../runtime/use-server-sends-mail";
import { useAccountServer } from "./account-server";
import { CodeInput } from "./code-input";
import { isEmail } from "./email";
import { KeyForm } from "./key-form";
import { KitStep } from "./kit-step";
import { MessagePage } from "./message-page";
import { NewPasswordField, SHORTEST_PASSWORD } from "./new-password-field";
import {
	OutsideForm,
	OutsidePage,
	PageHead,
	QuietLinks,
	quietLink,
} from "./outside-page";
import { useAttempt } from "./use-attempt";
import { useSignUpIsOpen } from "./use-sign-up-is-open";
import { useStep } from "./use-step";

const STEPS = ["email", "code", "recoveryKey", "password"] as const;

/** How the last try ended without new credentials that this page could show. */
type Ended = "notChanged" | "unknown";

/** Forgot the master password: email, code, Recovery Key, a new password, a new kit. */
export function RecoverPage() {
	const { m } = useI18n();
	const navigate = useNavigate();
	const runtime = useRuntimeClient();
	const session = useRuntimeSession();
	const { api, url: serverUrl, wholeAddress } = useAccountServer();
	// Whoever lost the password should hear at once if this browser is not let in.
	useSignUpIsOpen();
	const checkKit = useCheckKit();
	const sendsMail = useServerSendsMail(() => api);
	const [email, setEmail] = useState(
		() => deriveActiveAccountDisplayIdentity(session)?.email ?? "",
	);
	const [isProved, setIsProved] = useState(false);
	const [recoveryKey, setRecoveryKey] = useState("");
	const [isKeyRejected, setIsKeyRejected] = useState(false);
	const [ended, setEnded] = useState<Ended | null>(null);
	const [recovered, setRecovered] = useState<{
		kit: EmergencyKit;
		name: string | undefined;
		/** `null` if this Device could not open the Account. */
		accountId: string | null;
	} | null>(null);
	const { step, goTo, goBack } = useStep(STEPS, (step) =>
		step === "email" || step === "code"
			? step === "email" || email !== ""
			: isProved && (step === "recoveryKey" || recoveryKey !== ""),
	);

	// Core keeps the proof of the email address until the recovery ends, or this page is left.
	useEffect(
		() => () => {
			void runtime.discardAccountSetup().catch(() => undefined);
		},
		[runtime],
	);

	if (recovered)
		return (
			<KitStep
				title={m.kit_title_new()}
				text={recovered.accountId ? m.kit_text_new() : m.recover_done_sign_in()}
				step={[5, 5]}
				kit={recovered.kit}
				name={recovered.name || email}
				onDone={(lastCharacters) => {
					const { accountId } = recovered;
					// The settings say from now on that somebody has seen the sheet.
					if (accountId !== null && lastCharacters)
						void checkKit(accountId, lastCharacters).catch(() => undefined);
					toast.success(m.recover_done());
					void navigate({
						to: recovered.accountId ? "/vaults" : "/login",
						replace: true,
					});
				}}
			/>
		);
	if (sendsMail === false)
		return (
			<MessagePage
				sign={<IconMail />}
				title={m.recover_no_mail_title()}
				text={m.recover_no_mail_text()}
			>
				<Button size="wide" render={<Link to="/login" />}>
					{m.ui_back()}
				</Button>
			</MessagePage>
		);

	switch (step) {
		case "email":
			return (
				<EmailStep
					email={email}
					ended={ended}
					onSent={(address) => {
						setEmail(address);
						setEnded(null);
						setIsProved(false);
						goTo("code");
					}}
				/>
			);
		case "code":
			return (
				<CodeStep
					email={email}
					onProved={() => {
						setIsProved(true);
						goTo("recoveryKey");
					}}
					onBack={goBack}
				/>
			);
		case "recoveryKey":
			return (
				<OutsidePage beside={<KitPicture asked="recoveryKey" />}>
					<PageHead title={m.recover_key_title()} step={[3, 5]}>
						{m.recover_key_text()}
					</PageHead>
					<KeyForm
						kind={RECOVERY_KEY}
						email={email}
						value={recoveryKey}
						onChange={(next) => {
							setIsKeyRejected(false);
							setRecoveryKey(next);
						}}
						error={isKeyRejected ? m.recover_key_rejected() : undefined}
						onDone={() => goTo("password")}
						onBack={goBack}
					/>
				</OutsidePage>
			);
		case "password":
			return (
				<PasswordStep
					recoveryKey={recoveryKey}
					onRecovered={async ({ secretKey, accountId }) =>
						setRecovered({
							kit: {
								// The keys are shown only now, so a missing address must not hold them back.
								serverUrl: await wholeAddress().catch(() => serverUrl),
								email,
								secretKey,
								recoveryKey,
							},
							accountId,
							name: runtime
								.session()
								.getSnapshot()
								.accounts.find((account) => account.accountId === accountId)
								?.displayIdentity?.name,
						})
					}
					onKeyRejected={() => {
						setIsKeyRejected(true);
						goTo("recoveryKey");
					}}
					onEnded={(how) => {
						setEnded(how);
						setIsProved(false);
						setRecoveryKey("");
						goTo("email");
					}}
					onBack={goBack}
				/>
			);
	}
}

/** Has a code sent. The Server never says whether there is an Account for this address. */
function useSendCode() {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const { url: serverUrl, insecureTransportConfirmed } = useAccountServer();
	return async (email: string): Promise<string | null> => {
		try {
			await runtime.sendRecoveryCode({
				serverUrl,
				insecureTransportConfirmed,
				email,
			});
			return null;
		} catch (error) {
			return errorText(error, m.recover_email_refused());
		}
	};
}

function EmailStep({
	email,
	ended,
	onSent,
}: {
	email: string;
	ended: Ended | null;
	onSent: (email: string) => void;
}) {
	const { m } = useI18n();
	const [value, setValue] = useState(email);
	const [error, setError] = useState<string>();
	const sending = useAttempt();
	const sendCode = useSendCode();
	return (
		<OutsidePage>
			{ended && (
				<Notice
					role="alert"
					data-testid="recover-ended"
					sign={<IconCircleAlert />}
					className="mb-6"
					title={
						ended === "unknown"
							? m.recover_unknown_title()
							: m.recover_not_changed_title()
					}
				>
					{ended === "unknown"
						? m.recover_unknown_text()
						: m.recover_not_changed_text()}
				</Notice>
			)}
			<PageHead title={m.master_password_forgot()} step={[1, 5]}>
				{m.recover_email_text()}
			</PageHead>
			<OutsideForm
				testId="recover-email-form"
				onSubmit={() =>
					void sending.run(async () => {
						const address = value.trim().toLowerCase();
						if (!isEmail(address)) return setError(m.sign_in_email_invalid());
						const problem = await sendCode(address);
						if (problem) setError(problem);
						else onSent(address);
					})
				}
			>
				<Field label={m.sign_in_email()} error={error} isTall>
					<Input
						id="email"
						type="email"
						autoComplete="username"
						autoCapitalize="off"
						autoFocus
						value={value}
						onValueChange={(next) => {
							setError(undefined);
							setValue(next);
						}}
					/>
				</Field>
				<Button
					type="submit"
					variant="main"
					size="wide"
					busy={sending.isRunning && m.recover_email_busy()}
				>
					{m.recover_email_action()}
				</Button>
			</OutsideForm>
			<QuietLinks>
				<Link to="/login" className={quietLink}>
					{m.ui_back()}
				</Link>
			</QuietLinks>
		</OutsidePage>
	);
}

function CodeStep({
	email,
	onProved,
	onBack,
}: {
	email: string;
	onProved: () => void;
	onBack: () => void;
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const { url: serverUrl, insecureTransportConfirmed } = useAccountServer();
	const [code, setCode] = useState("");
	const [error, setError] = useState<string>();
	const checking = useAttempt();
	const sending = useAttempt();
	const sendCode = useSendCode();

	const check = () =>
		checking.run(async () => {
			if (code.length !== 6) return;
			try {
				const isRight = await runtime.verifyRecovery({
					serverUrl,
					insecureTransportConfirmed,
					email,
					code,
				});
				if (isRight) onProved();
				else setError(m.recover_code_wrong());
			} catch (cause) {
				setError(errorText(cause, m.recover_code_wrong()));
			}
		});

	return (
		<OutsidePage>
			<PageHead title={m.recover_code_title()} step={[2, 5]}>
				{m.recover_code_text({ email })}
			</PageHead>
			<OutsideForm testId="recover-code-form" onSubmit={check}>
				<CodeInput
					value={code}
					error={error}
					onChange={(next) => {
						setError(undefined);
						setCode(next);
					}}
				/>
				<Button
					type="submit"
					variant="main"
					size="wide"
					disabled={code.length !== 6}
					busy={checking.isRunning && m.recover_code_busy()}
				>
					{m.outside_continue()}
				</Button>
			</OutsideForm>
			<QuietLinks>
				<button
					type="button"
					disabled={sending.isRunning}
					onClick={() =>
						void sending.run(async () => {
							const problem = await sendCode(email);
							if (problem) toast.error(problem);
							else toast.success(m.recover_code_sent_again());
						})
					}
					className={quietLink}
				>
					{m.recover_code_again()}
				</button>
				<button type="button" onClick={onBack} className={quietLink}>
					{m.ui_back()}
				</button>
			</QuietLinks>
		</OutsidePage>
	);
}

function PasswordStep({
	recoveryKey,
	onRecovered,
	onKeyRejected,
	onEnded,
	onBack,
}: {
	recoveryKey: string;
	onRecovered: (result: {
		secretKey: string;
		accountId: string | null;
	}) => void;
	onKeyRejected: () => void;
	onEnded: (how: Ended) => void;
	onBack: () => void;
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const [password, setPassword] = useState("");
	const [error, setError] = useState<string>();
	const setting = useAttempt();

	const recover = () =>
		setting.run(async () => {
			if (password.length < SHORTEST_PASSWORD) {
				setError(m.master_password_too_short());
				return document.getElementById("password")?.focus();
			}
			try {
				const answer = await runtime.recoverAccount({
					recoveryKey,
					newMasterPassword: password,
				});
				if (answer.type === "recoveryKeyRejected") return onKeyRejected();
				onRecovered({
					secretKey: answer.secretKey,
					accountId: answer.accountId ?? null,
				});
			} catch (cause) {
				const code = transportErrorCode(cause);
				// The proof of the address still counts, so the person stays here and tries again later.
				if (code === "RATE_LIMITED") return setError(errorText(cause));
				if (code === "CONNECTION_REQUIRED" || code === "RETRYABLE_TRANSPORT")
					return setError(m.recover_password_no_connection());
				onEnded(mayHaveBeenApplied(cause) ? "unknown" : "notChanged");
			}
		});

	return (
		<OutsidePage>
			<PageHead title={m.recover_password_title()} step={[4, 5]}>
				{m.recover_password_text()}
			</PageHead>
			<OutsideForm testId="recover-password-form" onSubmit={recover}>
				<NewPasswordField
					autoFocus
					value={password}
					onChange={(next) => {
						setError(undefined);
						setPassword(next);
					}}
					error={error}
				/>
				<Button
					type="submit"
					variant="main"
					size="wide"
					busy={setting.isRunning && m.recover_password_busy()}
				>
					{m.recover_password_action()}
				</Button>
			</OutsideForm>
			<QuietLinks>
				<button
					type="button"
					onClick={onBack}
					disabled={setting.isRunning}
					className={quietLink}
				>
					{m.ui_back()}
				</button>
			</QuietLinks>
		</OutsidePage>
	);
}

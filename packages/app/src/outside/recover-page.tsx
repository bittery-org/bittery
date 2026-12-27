import {
	type EmergencyKit,
	transportErrorCode,
} from "@bittery/client-runtime/client";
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
import { IconCircleAlert } from "@bittery/ui/icons";
import { Link, useNavigate } from "@tanstack/react-router";
import { useEffect, useRef, useState } from "react";
import { RECOVERY_KEY } from "../kit/keys";
import { KitPicture } from "../kit/kit-sheet";
import { useCheckKit } from "../kit/use-check-kit";
import { useServerSendsMail } from "../runtime/use-server-meta";
import { useAccountServer } from "./account-server";
import { CodeInput } from "./code-input";
import { isEmail } from "./email";
import { KeyForm } from "./key-form";
import { KitStep } from "./kit-step";
import { NewPasswordStep } from "./new-password-field";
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

const STEPS = ["email", "code", "recoveryKey", "password", "kit"] as const;

/** How the last try ended without new credentials that this page knows of. */
type Ended = "notChanged" | "unknown";

/** Where a step is among all of them. A Server that sends no mail skips the code. */
const place = (
	step: (typeof STEPS)[number],
	sendsMail: boolean,
): [number, number] => {
	const steps = STEPS.filter((each) => sendsMail || each !== "code");
	return [steps.indexOf(step) + 1, steps.length];
};

/**
 * Forgot the master password: email, code, Recovery Key, a new password, a new kit. Nothing changes before
 * the new kit is saved, so one of the two sheets always opens the Account.
 */
export function RecoverPage() {
	const { m } = useI18n();
	const navigate = useNavigate();
	const runtime = useRuntimeClient();
	const session = useRuntimeSession();
	const { api, url } = useAccountServer();
	// Whoever lost the password should hear at once if this browser is not let in.
	useSignUpIsOpen();
	// Nobody reads about a mail before it is certain that this Server sends any.
	const seemsToSendMail = useServerSendsMail(() => api, url) === true;
	/** Whether this recovery needs a code, once the Server has said so. */
	const [isCodeNeeded, setIsCodeNeeded] = useState<boolean>();
	const sendsMail = isCodeNeeded ?? seemsToSendMail;
	const [email, setEmail] = useState(
		() => deriveActiveAccountDisplayIdentity(session)?.email ?? "",
	);
	/** The code was right, or the Server needs none. */
	const [isBegun, setIsBegun] = useState(false);
	const [recoveryKey, setRecoveryKey] = useState("");
	const [kit, setKit] = useState<EmergencyKit | null>(null);
	const [masterPassword, setMasterPassword] = useState("");
	const [ended, setEnded] = useState<Ended | null>(null);
	const { step, goTo, goBack } = useStep(STEPS, (step) => {
		if (step === "email") return true;
		if (step === "code") return isCodeNeeded === true;
		if (step === "recoveryKey") return isBegun;
		return kit !== null && (step === "password" || masterPassword !== "");
	});

	// Core keeps the proof of the email address until the recovery ends, or this page is left.
	useEffect(
		() => () => {
			void runtime.discardAccountSetup().catch(() => undefined);
		},
		[runtime],
	);

	/** Core forgets what it had as soon as it is asked for something new, whatever comes of that. */
	const leaveBehind = () => {
		setKit(null);
		setIsBegun(false);
	};

	const begin = (address: string, isCodeNeeded: boolean) => {
		if (address !== email) {
			setRecoveryKey("");
			setMasterPassword("");
		}
		setEmail(address);
		setEnded(null);
		setIsCodeNeeded(isCodeNeeded);
		setIsBegun(!isCodeNeeded);
	};

	const startAgain = (how: Ended) => {
		leaveBehind();
		setEnded(how);
		setRecoveryKey("");
		setMasterPassword("");
		goTo("email");
	};

	switch (step) {
		case "email":
			return (
				<EmailStep
					email={email}
					ended={ended}
					sendsMail={sendsMail}
					onAsk={leaveBehind}
					onBegun={(address, isCodeNeeded) => {
						begin(address, isCodeNeeded);
						goTo(isCodeNeeded ? "code" : "recoveryKey");
					}}
				/>
			);
		case "code":
			return (
				<CodeStep
					email={email}
					onAsk={leaveBehind}
					onProved={() => {
						setIsBegun(true);
						goTo("recoveryKey");
					}}
					onSentAgain={(isCodeNeeded) => {
						begin(email, isCodeNeeded);
						if (isCodeNeeded) toast.success(m.recover_code_sent_again());
						// The Server sends no mail any more.
						else goTo("recoveryKey");
					}}
					onBack={goBack}
				/>
			);
		case "recoveryKey":
			return (
				<RecoveryKeyStep
					email={email}
					step={place("recoveryKey", sendsMail)}
					value={recoveryKey}
					onChange={setRecoveryKey}
					onAsk={() => setKit(null)}
					onPrepared={(kit) => {
						setKit(kit);
						goTo("password");
					}}
					onEnded={startAgain}
					onBack={goBack}
				/>
			);
		case "password":
			return (
				<NewPasswordStep
					head={
						<PageHead
							title={m.recover_password_title()}
							step={place("password", sendsMail)}
						>
							{m.recover_password_text()}
						</PageHead>
					}
					testId="recover-password-form"
					onDone={(password) => {
						setMasterPassword(password);
						goTo("kit");
					}}
					onBack={goBack}
				/>
			);
		case "kit":
			// The step is only reachable with a kit.
			return (
				kit && (
					<NewKitStep
						kit={kit}
						step={place("kit", sendsMail)}
						newMasterPassword={masterPassword}
						onRecovered={(accountId) => {
							toast.success(m.recover_done());
							void navigate({
								to: accountId ? "/vaults" : "/login",
								replace: true,
							});
						}}
						onEnded={startAgain}
					/>
				)
			);
	}
}

/** Whether the same keys can be sent again, because the Server has changed nothing. */
function canTryAgain(error: unknown): boolean {
	const code = transportErrorCode(error);
	return (
		code === "RATE_LIMITED" ||
		code === "CONNECTION_REQUIRED" ||
		code === "RETRYABLE_TRANSPORT"
	);
}

/** Whether somebody has left this step. An answer that comes later must not move them from where they are. */
function useIsGone() {
	const isGone = useRef(false);
	useEffect(() => {
		isGone.current = false;
		return () => {
			isGone.current = true;
		};
	}, []);
	return () => isGone.current;
}

function RecoveryKeyStep({
	email,
	step,
	value,
	onChange,
	onAsk,
	onPrepared,
	onEnded,
	onBack,
}: {
	email: string;
	step: [number, number];
	value: string;
	onChange: (value: string) => void;
	/** From here on Core may have other keys than those of an earlier kit. */
	onAsk: () => void;
	onPrepared: (kit: EmergencyKit) => void;
	onEnded: (how: Ended) => void;
	onBack: () => void;
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const [error, setError] = useState<string>();
	const checking = useAttempt();
	const isGone = useIsGone();
	const check = () =>
		checking.run(async () => {
			onAsk();
			try {
				const kit = await runtime.prepareRecovery(value);
				if (isGone()) return;
				if (kit) onPrepared(kit);
				else setError(m.recover_key_rejected());
			} catch (cause) {
				if (isGone()) return;
				if (canTryAgain(cause)) setError(errorText(cause));
				else onEnded("notChanged");
			}
		});
	return (
		<OutsidePage beside={<KitPicture asked="recoveryKey" />}>
			<PageHead title={m.recover_key_title()} step={step}>
				{m.recover_key_text()}
			</PageHead>
			<KeyForm
				kind={RECOVERY_KEY}
				email={email}
				value={value}
				onChange={(next) => {
					setError(undefined);
					onChange(next);
				}}
				error={error}
				busy={checking.isRunning && m.recover_key_busy()}
				onDone={check}
				onBack={onBack}
			/>
		</OutsidePage>
	);
}

/** The keys on the sheet count once somebody has saved it. */
function NewKitStep({
	kit,
	step,
	newMasterPassword,
	onRecovered,
	onEnded,
}: {
	kit: EmergencyKit;
	step: [number, number];
	newMasterPassword: string;
	/** `null` if this Device could not open the Account. */
	onRecovered: (accountId: string | null) => void;
	onEnded: (how: Ended) => void;
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const checkKit = useCheckKit();
	const setting = useAttempt();
	const recover = (lastCharacters: string | null) =>
		setting.run(async () => {
			try {
				const { accountId } = await runtime.recoverAccount({
					newMasterPassword,
				});
				// The settings say from now on that somebody has seen the sheet.
				if (accountId !== null && lastCharacters)
					void checkKit(accountId, lastCharacters).catch(() => undefined);
				onRecovered(accountId);
			} catch (cause) {
				if (transportErrorCode(cause) === "RATE_LIMITED")
					toast.error(errorText(cause));
				else if (canTryAgain(cause))
					toast.error(m.recover_password_no_connection());
				else onEnded(mayHaveBeenApplied(cause) ? "unknown" : "notChanged");
			}
		});
	return (
		<KitStep
			title={m.kit_title_new()}
			text={m.kit_text_new()}
			step={step}
			kit={kit}
			name={kit.email}
			busy={setting.isRunning && m.recover_password_busy()}
			onDone={recover}
		/>
	);
}

/**
 * Has a code sent, if this Server sends mail. It never says whether there is an Account for this address.
 * Answers whether the person has to enter one, or what went wrong.
 */
function useSendCode() {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const { url: serverUrl, insecureTransportConfirmed } = useAccountServer();
	return async (email: string): Promise<boolean | string> => {
		try {
			return await runtime.sendRecoveryCode({
				serverUrl,
				insecureTransportConfirmed,
				email,
			});
		} catch (error) {
			return errorText(error, m.recover_email_refused());
		}
	};
}

function EmailStep({
	email,
	ended,
	sendsMail,
	onAsk,
	onBegun,
}: {
	email: string;
	ended: Ended | null;
	sendsMail: boolean;
	onAsk: () => void;
	onBegun: (email: string, isCodeNeeded: boolean) => void;
}) {
	const { m } = useI18n();
	const [value, setValue] = useState(email);
	const [error, setError] = useState<string>();
	const sending = useAttempt();
	const isGone = useIsGone();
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
			<PageHead
				title={m.master_password_forgot()}
				step={place("email", sendsMail)}
			>
				{sendsMail ? m.recover_email_text() : m.recover_email_text_no_mail()}
			</PageHead>
			<OutsideForm
				testId="recover-email-form"
				onSubmit={() =>
					void sending.run(async () => {
						const address = value.trim().toLowerCase();
						if (!isEmail(address)) return setError(m.sign_in_email_invalid());
						onAsk();
						const sent = await sendCode(address);
						if (isGone()) return;
						if (typeof sent === "string") setError(sent);
						else onBegun(address, sent);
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
					busy={
						sending.isRunning &&
						(sendsMail ? m.recover_email_busy() : m.outside_waiting())
					}
				>
					{sendsMail ? m.recover_email_action() : m.outside_continue()}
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
	onAsk,
	onProved,
	onSentAgain,
	onBack,
}: {
	email: string;
	onAsk: () => void;
	onProved: () => void;
	/** Whether there is a new code, or the Server needs none any more. */
	onSentAgain: (isCodeNeeded: boolean) => void;
	onBack: () => void;
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const { url: serverUrl, insecureTransportConfirmed } = useAccountServer();
	const [code, setCode] = useState("");
	const [error, setError] = useState<string>();
	const checking = useAttempt();
	const sending = useAttempt();
	const isGone = useIsGone();
	const sendCode = useSendCode();

	const check = () =>
		checking.run(async () => {
			if (code.length !== 6) return;
			onAsk();
			try {
				const isRight = await runtime.verifyRecovery({
					serverUrl,
					insecureTransportConfirmed,
					email,
					code,
				});
				if (isGone()) return;
				if (isRight) onProved();
				else setError(m.recover_code_wrong());
			} catch (cause) {
				setError(errorText(cause, m.recover_code_wrong()));
			}
		});

	return (
		<OutsidePage>
			<PageHead title={m.recover_code_title()} step={place("code", true)}>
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
							onAsk();
							const sent = await sendCode(email);
							if (isGone()) return;
							if (typeof sent === "string") toast.error(sent);
							else onSentAgain(sent);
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

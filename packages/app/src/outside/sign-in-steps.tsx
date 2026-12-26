import { RuntimeRequestError } from "@bittery/client-runtime/client";
import { errorText } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, Field, Input, SecretInput, toast } from "@bittery/ui";
import { useQuery } from "@tanstack/react-query";
import { Link } from "@tanstack/react-router";
import { type ReactNode, useState } from "react";
import { SECRET_KEY } from "../kit/keys";
import { KitPicture } from "../kit/kit-sheet";
import { useAccountServer } from "./account-server";
import { isEmail } from "./email";
import { KeyForm } from "./key-form";
import {
	OutsideForm,
	OutsidePage,
	PageHead,
	QuietLinks,
	quietLink,
	SmallPrint,
} from "./outside-page";
import { useAttempt } from "./use-attempt";
import { useStep } from "./use-step";

export const SIGN_IN_STEPS = ["email", "secretKey", "password"] as const;

/** A new Device: three short questions, or four if it had to ask for the Server first. */
export function SignInSteps({
	email: knownEmail = "",
	why,
	others,
	onBack,
	onOpen,
}: {
	/** The address somebody was invited with. */
	email?: string;
	/** What happened here, if nobody chose to come to this page. */
	why?: { title: string; text: string };
	/** The way to the Accounts that are still here. */
	others?: ReactNode;
	/** Out of the first step, to the page that led here. */
	onBack?: () => void;
	/** Core has stored everything that the next visit needs. */
	onOpen?: () => void;
}) {
	const { m } = useI18n();
	const { askAgain } = useAccountServer();
	const [email, setEmail] = useState(knownEmail);
	// Only here, and only until this page is left. The master password never leaves its own step.
	const [secretKey, setSecretKey] = useState("");
	const { step, goTo, goBack } = useStep(SIGN_IN_STEPS, (step) =>
		step === "email"
			? true
			: step === "secretKey"
				? email !== ""
				: secretKey !== "",
	);
	const marks = (at: number) =>
		askAgain ? ([at + 1, 4] as const) : ([at, 3] as const);

	if (step === "email")
		return (
			<EmailStep
				email={email}
				why={why}
				step={marks(1)}
				onDone={(next) => {
					// A key belongs to one Account.
					if (next !== email) setSecretKey("");
					setEmail(next);
					goTo("secretKey");
				}}
				others={others}
				back={
					(onBack ?? askAgain) && (
						<button
							type="button"
							onClick={onBack ?? askAgain}
							className={quietLink}
						>
							{onBack ? m.ui_back() : m.server_step_other()}
						</button>
					)
				}
			/>
		);
	if (step === "secretKey")
		return (
			<SecretKeyStep
				email={email}
				step={marks(2)}
				value={secretKey}
				onChange={setSecretKey}
				onDone={() => goTo("password")}
				onBack={goBack}
			/>
		);
	return (
		<PasswordStep
			email={email}
			secretKey={secretKey}
			step={marks(3)}
			onBack={goBack}
			onOpen={onOpen}
		/>
	);
}

type Marks = readonly [step: number, of: number];

function EmailStep({
	email,
	why,
	step,
	onDone,
	others,
	back,
}: {
	email: string;
	why?: { title: string; text: string };
	step: Marks;
	onDone: (email: string) => void;
	others?: ReactNode;
	back?: ReactNode;
}) {
	const { m } = useI18n();
	const [value, setValue] = useState(email);
	const [error, setError] = useState<string>();
	return (
		<OutsidePage>
			<PageHead title={why?.title ?? m.sign_in_title()} step={step}>
				{why?.text ?? m.sign_in_text()}
			</PageHead>
			<OutsideForm
				testId="signin-form"
				onSubmit={() => {
					const written = value.trim().toLowerCase();
					if (isEmail(written)) onDone(written);
					else setError(m.sign_in_email_invalid());
				}}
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
				<Button type="submit" variant="main" size="wide">
					{m.outside_continue()}
				</Button>
			</OutsideForm>
			{(others || back) && (
				<QuietLinks>
					{others}
					{back}
				</QuietLinks>
			)}
			<SmallPrint>{m.sign_in_no_account()}</SmallPrint>
		</OutsidePage>
	);
}

function SecretKeyStep({
	email,
	step,
	value,
	onChange,
	onDone,
	onBack,
}: {
	email: string;
	step: Marks;
	value: string;
	onChange: (value: string) => void;
	onDone: () => void;
	onBack: () => void;
}) {
	const { m } = useI18n();
	const { api, url } = useAccountServer();
	// The Server knows how the key begins. Whoever has two kits sees which one is meant.
	const { data: begins } = useQuery({
		queryKey: ["api", "v1", "auth", "email-checks", url, email],
		queryFn: async () =>
			(await api.auth.checkEmail({ email })).data.secretKeyHint ?? null,
		retry: false,
		// It only helps. The page works without it.
		meta: { showsOwnError: true },
	});
	return (
		<OutsidePage beside={<KitPicture asked="secretKey" begins={begins} />}>
			<PageHead title={m.sign_in_key_title()} step={step}>
				{m.sign_in_key_text()}
			</PageHead>
			<KeyForm
				kind={SECRET_KEY}
				email={email}
				value={value}
				onChange={onChange}
				hint={begins ? m.sign_in_key_begins({ hint: begins }) : undefined}
				onDone={onDone}
				onBack={onBack}
			/>
		</OutsidePage>
	);
}

function PasswordStep({
	email,
	secretKey,
	step,
	onBack,
	onOpen,
}: {
	email: string;
	secretKey: string;
	step: Marks;
	onBack: () => void;
	onOpen?: () => void;
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const { url: serverUrl, insecureTransportConfirmed } = useAccountServer();
	const [masterPassword, setMasterPassword] = useState("");
	const [error, setError] = useState<string>();
	const signingIn = useAttempt();

	const signIn = () =>
		signingIn.run(async () => {
			if (masterPassword === "") return setError(m.master_password_missing());
			try {
				await runtime.signIn({
					serverUrl,
					email,
					masterPassword,
					secretKey,
					insecureTransportConfirmed,
				});
				toast.success(m.sign_in_done());
				onOpen?.();
			} catch (cause) {
				setError(
					cause instanceof RuntimeRequestError &&
						cause.code === "CREDENTIALS_REJECTED"
						? m.sign_in_wrong()
						: errorText(cause),
				);
				document.getElementById("password")?.focus();
			}
		});

	return (
		<OutsidePage>
			<PageHead title={m.sign_in_password_title()} step={step}>
				{m.sign_in_password_text({ email })}
			</PageHead>
			<OutsideForm testId="signin-password-form" onSubmit={signIn}>
				<Field label={m.master_password()} error={error} isTall>
					<SecretInput
						id="password"
						autoComplete="current-password"
						autoFocus
						value={masterPassword}
						onValueChange={(next) => {
							setError(undefined);
							setMasterPassword(next);
						}}
					/>
				</Field>
				<Button
					type="submit"
					variant="main"
					size="wide"
					busy={signingIn.isRunning && m.sign_in_busy()}
					data-testid="signin-submit-button"
				>
					{m.sign_in_action()}
				</Button>
			</OutsideForm>
			<QuietLinks>
				<Link to="/recover" className={quietLink}>
					{m.master_password_forgot()}
				</Link>
				<button
					type="button"
					onClick={onBack}
					disabled={signingIn.isRunning}
					className={quietLink}
				>
					{m.ui_back()}
				</button>
			</QuietLinks>
		</OutsidePage>
	);
}

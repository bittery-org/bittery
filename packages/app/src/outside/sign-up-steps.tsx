import type { EmergencyKit } from "@bittery/client-runtime/client";
import {
	errorText,
	mayHaveBeenApplied,
} from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, Field, Input, Notice, toast } from "@bittery/ui";
import { IconCircleAlert, IconKey, IconRefresh } from "@bittery/ui/icons";
import { useEffect, useState } from "react";
import { useCheckKit } from "../kit/use-check-kit";
import { useAccountServer } from "./account-server";
import { isEmail } from "./email";
import { KitStep } from "./kit-step";
import { MessagePage } from "./message-page";
import { NewPasswordField, SHORTEST_PASSWORD } from "./new-password-field";
import {
	OutsideForm,
	OutsidePage,
	PageHead,
	QuietLinks,
	quietLink,
	SmallPrint,
	WaitingPage,
} from "./outside-page";
import { useAttempt } from "./use-attempt";
import { useStep } from "./use-step";

export const INVITED_SIGN_UP_STEPS = ["person", "kit"] as const;

interface SignUpEnd {
	/** The Account is there and open. */
	onOpen: () => void;
	/** The Account is there, but this Device could not open it. */
	onSignIn: () => void;
}

/** The first person on a new Server. Everybody after that comes with an Invitation. */
export function FirstSignUp(end: SignUpEnd) {
	const { m } = useI18n();
	const [name, setName] = useState("");
	const [email, setEmail] = useState("");
	const [masterPassword, setMasterPassword] = useState("");
	const { step, goTo, goBack } = useStep(
		["begin", "name", "password", "kit"],
		(step) =>
			step === "begin" ||
			step === "name" ||
			(name !== "" && (step === "password" || masterPassword !== "")),
	);

	if (step === "begin")
		return (
			<OutsidePage>
				<PageHead title={m.sign_up_first_title()} hasFocus>
					{m.sign_up_first_text()}
				</PageHead>
				<Button variant="main" size="wide" onClick={() => goTo("name")}>
					{m.sign_up_first_action()}
				</Button>
				<SmallPrint>{m.sign_up_first_note()}</SmallPrint>
			</OutsidePage>
		);
	if (step === "name")
		return (
			<NameStep
				name={name}
				email={email}
				onDone={(person) => {
					setName(person.name);
					setEmail(person.email);
					goTo("password");
				}}
			/>
		);
	if (step === "password")
		return (
			<PasswordStep
				onDone={(password) => {
					setMasterPassword(password);
					goTo("kit");
				}}
				onBack={goBack}
			/>
		);
	return (
		<AccountStep
			account={{ name, email, masterPassword, invitationToken: null }}
			step={[3, 3]}
			{...end}
		/>
	);
}

/** Somebody with an Invitation. The address is the one it was sent to, so there is less to ask. */
export function InvitedSignUp({
	email,
	invitedBy,
	invitationToken,
	onBack,
	...end
}: SignUpEnd & {
	email: string;
	invitedBy: string;
	invitationToken: string;
	onBack: () => void;
}) {
	const { m } = useI18n();
	const [name, setName] = useState("");
	const [masterPassword, setMasterPassword] = useState("");
	const [writtenName, setWrittenName] = useState("");
	const [writtenPassword, setWrittenPassword] = useState("");
	const [errors, setErrors] = useState<{ name?: string; password?: string }>(
		{},
	);
	const { step, goTo } = useStep(
		INVITED_SIGN_UP_STEPS,
		(step) => step === "person" || masterPassword !== "",
	);

	if (step === "kit")
		return (
			<AccountStep
				account={{ name, email, masterPassword, invitationToken }}
				step={[2, 2]}
				{...end}
			/>
		);
	return (
		<OutsidePage>
			<PageHead title={m.sign_up_invited_title()} step={[1, 2]}>
				{m.sign_up_invited_text({
					name: invitedBy.split(" ")[0] ?? invitedBy,
				})}
			</PageHead>
			<OutsideForm
				testId="signup-form"
				onSubmit={() => {
					const missing = {
						name:
							writtenName.trim() === "" ? m.sign_up_name_title() : undefined,
						password:
							writtenPassword.length < SHORTEST_PASSWORD
								? m.master_password_too_short()
								: undefined,
					};
					setErrors(missing);
					if (missing.name || missing.password) {
						document
							.getElementById(missing.name ? "name" : "password")
							?.focus();
						return;
					}
					setName(writtenName.trim());
					setMasterPassword(writtenPassword);
					setWrittenPassword("");
					goTo("kit");
				}}
			>
				<Field label={m.sign_up_name()} error={errors.name} isTall>
					<Input
						id="name"
						autoComplete="name"
						autoFocus
						value={writtenName}
						onValueChange={(next) => {
							setErrors({ ...errors, name: undefined });
							setWrittenName(next);
						}}
					/>
				</Field>
				<NewPasswordField
					value={writtenPassword}
					onChange={(next) => {
						setErrors({ ...errors, password: undefined });
						setWrittenPassword(next);
					}}
					error={errors.password}
				/>
				<Button type="submit" variant="main" size="wide">
					{m.outside_continue()}
				</Button>
			</OutsideForm>
			<QuietLinks>
				<button type="button" onClick={onBack} className={quietLink}>
					{m.ui_back()}
				</button>
			</QuietLinks>
			<SmallPrint>{m.sign_up_invited_email({ email })}</SmallPrint>
		</OutsidePage>
	);
}

function NameStep({
	name,
	email,
	onDone,
}: {
	name: string;
	email: string;
	onDone: (person: { name: string; email: string }) => void;
}) {
	const { m } = useI18n();
	const [person, setPerson] = useState({ name, email });
	const [errors, setErrors] = useState<{ name?: string; email?: string }>({});
	const change = (part: Partial<typeof person>) => {
		setErrors({});
		setPerson({ ...person, ...part });
	};
	return (
		<OutsidePage>
			<PageHead title={m.sign_up_name_title()} step={[1, 3]}>
				{m.sign_up_name_text()}
			</PageHead>
			<OutsideForm
				testId="signup-form"
				onSubmit={() => {
					const written = {
						name: person.name.trim(),
						email: person.email.trim().toLowerCase(),
					};
					const wrong = {
						name: written.name === "" ? m.sign_up_name_title() : undefined,
						email: isEmail(written.email)
							? undefined
							: m.sign_in_email_invalid(),
					};
					setErrors(wrong);
					if (!wrong.name && !wrong.email) return onDone(written);
					document.getElementById(wrong.name ? "name" : "email")?.focus();
				}}
			>
				<Field label={m.sign_up_name()} error={errors.name} isTall>
					<Input
						id="name"
						autoComplete="name"
						autoFocus
						value={person.name}
						onValueChange={(next) => change({ name: next })}
					/>
				</Field>
				<Field
					label={m.sign_in_email()}
					hint={m.sign_up_email_hint()}
					error={errors.email}
					isTall
				>
					<Input
						id="email"
						type="email"
						autoComplete="email"
						autoCapitalize="off"
						value={person.email}
						onValueChange={(next) => change({ email: next })}
					/>
				</Field>
				<Button type="submit" variant="main" size="wide">
					{m.outside_continue()}
				</Button>
			</OutsideForm>
		</OutsidePage>
	);
}

function PasswordStep({
	onDone,
	onBack,
}: {
	onDone: (masterPassword: string) => void;
	onBack: () => void;
}) {
	const { m } = useI18n();
	const [password, setPassword] = useState("");
	const [error, setError] = useState<string>();
	return (
		<OutsidePage>
			<PageHead title={m.sign_up_password_title()} step={[2, 3]}>
				{m.sign_up_password_text()}
			</PageHead>
			<OutsideForm
				testId="signup-password-form"
				onSubmit={() => {
					if (password.length >= SHORTEST_PASSWORD) return onDone(password);
					setError(m.master_password_too_short());
					document.getElementById("password")?.focus();
				}}
			>
				<NewPasswordField
					autoFocus
					value={password}
					onChange={(next) => {
						setError(undefined);
						setPassword(next);
					}}
					error={error}
				/>
				<Button type="submit" variant="main" size="wide">
					{m.outside_continue()}
				</Button>
			</OutsideForm>
			<QuietLinks>
				<button type="button" onClick={onBack} className={quietLink}>
					{m.ui_back()}
				</button>
			</QuietLinks>
		</OutsidePage>
	);
}

/**
 * The keys of the Account to be, and then the Account. Core creates and keeps the keys, and this page
 * only shows them. A signup that ended without an Account needs new ones.
 */
function AccountStep({
	account,
	step,
	onOpen,
	onSignIn,
}: SignUpEnd & {
	account: {
		name: string;
		email: string;
		masterPassword: string;
		invitationToken: string | null;
	};
	step: readonly [step: number, of: number];
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const {
		url: serverUrl,
		wholeAddress,
		insecureTransportConfirmed,
	} = useAccountServer();
	const creating = useAttempt();
	const checkKit = useCheckKit();
	const [attempt, setAttempt] = useState(0);
	const [kit, setKit] = useState<EmergencyKit | "failed" | null>(null);
	const [ended, setEnded] = useState<"notCreated" | "unknown" | null>(null);

	// biome-ignore lint/correctness/useExhaustiveDependencies: a new attempt asks for new keys
	useEffect(() => {
		let isLeft = false;
		setKit(null);
		// The kit has the whole address, or it would not lead back in on another Device.
		Promise.all([runtime.prepareSignup(), wholeAddress()]).then(
			([{ secretKey, recoveryKey }, serverUrl]) =>
				!isLeft &&
				setKit({ serverUrl, email: account.email, secretKey, recoveryKey }),
			() => !isLeft && setKit("failed"),
		);
		return () => {
			isLeft = true;
			void runtime.discardAccountSetup().catch(() => undefined);
		};
	}, [runtime, attempt]);

	const create = (lastCharacters: string | null) =>
		creating.run(async () => {
			try {
				const { accountId } = await runtime.completeSignup({
					serverUrl,
					insecureTransportConfirmed,
					vaultName: m.vault_first_name(),
					...account,
				});
				if (accountId === null) {
					toast.warning(m.sign_up_sign_in_again());
					return onSignIn();
				}
				// The settings say from now on that somebody has seen the sheet.
				if (lastCharacters)
					void checkKit(accountId, lastCharacters).catch(() => undefined);
				if (account.invitationToken === null) toast.success(m.sign_up_done());
				else toast.success(m.sign_up_done_invited(), { duration: 8000 });
				onOpen();
			} catch (error) {
				const isUnknown = mayHaveBeenApplied(error);
				if (!isUnknown) toast.error(errorText(error, m.sign_up_refused()));
				setEnded(isUnknown ? "unknown" : "notCreated");
				setAttempt((current) => current + 1);
			}
		});

	if (kit === null) return <WaitingPage />;
	if (kit === "failed")
		return (
			<MessagePage
				sign={<IconKey />}
				title={m.sign_up_keys_missing()}
				text={m.outside_silent_text()}
			>
				<Button
					variant="main"
					size="wide"
					onClick={() => setAttempt((current) => current + 1)}
				>
					<IconRefresh />
					{m.outside_silent_retry()}
				</Button>
			</MessagePage>
		);
	return (
		<KitStep
			key={attempt}
			title={m.kit_title()}
			text={m.kit_text()}
			step={step}
			kit={kit}
			name={account.name}
			busy={creating.isRunning && m.sign_up_busy()}
			onDone={create}
			notice={
				ended && (
					<Notice
						role="alert"
						data-testid="signup-ended"
						sign={<IconCircleAlert />}
						className="mb-6"
						title={
							ended === "unknown"
								? m.sign_up_unknown_title()
								: m.sign_up_not_created_title()
						}
					>
						{ended === "unknown"
							? m.sign_up_unknown_text()
							: m.sign_up_not_created_text()}
					</Notice>
				)
			}
		/>
	);
}

import {
	hasOnlyKeySigns,
	isComplete,
	SECRET_KEY,
	useAttempt,
} from "@bittery/app/for-extension";
import { RuntimeRequestError } from "@bittery/client-runtime/client";
import { errorText } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { readServerAddress } from "@bittery/shared/server-address";
import { isRemoteHttpServer } from "@bittery/shared/server-transport-policy";
import {
	Button,
	Field,
	Input,
	KeyField,
	SecretInput,
	Spinner,
	Switch,
} from "@bittery/ui";
import { IconLaptop } from "@bittery/ui/icons";
import { type ReactNode, useState } from "react";
import { tellApp, useApp } from "./app";
import { Asking } from "./frame";

/**
 * The window closes when somebody looks for their kit. What is no secret is still there afterwards. The part
 * behind the `#` of an address is one, so it stays out.
 */
const REMEMBERED = "bittery_window_start";

interface Known {
	/** What somebody has typed. */
	address: string;
	email: string;
}

function readKnown(): Known {
	try {
		const { address, email } = JSON.parse(
			localStorage.getItem(REMEMBERED) ?? "",
		);
		return { address: String(address), email: String(email) };
	} catch {
		return { address: "", email: "" };
	}
}

/** With the desktop app one click is enough. Without it somebody types who they are. */
export function Start(props: Parameters<typeof SignIn>[0]) {
	const app = useApp();
	const [types, setTypes] = useState(false);
	const isFirst = !props.onDone && !props.onCancel;
	if (!isFirst || types || !app?.canConnect) return <SignIn {...props} />;
	return <Welcome connecting={app.connecting} onTypes={() => setTypes(true)} />;
}

function Welcome({
	connecting,
	onTypes,
}: {
	connecting: "asks" | "refused" | null;
	onTypes: () => void;
}) {
	const { m } = useI18n();
	const asks = connecting === "asks";
	return (
		<Asking
			isDoor
			title={m.window_welcome()}
			text={m.window_welcome_text()}
			className="min-h-105"
		>
			<Button
				variant="main"
				size="wide"
				disabled={asks}
				onClick={() => void tellApp({ type: "connect" })}
			>
				{asks ? <Spinner /> : <IconLaptop />}
				{asks ? m.window_connect_asks() : m.window_connect()}
			</Button>
			<Button variant="quiet" onClick={onTypes} className="mt-1.5 self-center">
				{m.window_sign_in_self()}
			</Button>
			{connecting === "refused" && (
				<p role="alert" className="mt-4 text-pretty text-small">
					{m.window_connect_refused()}
				</p>
			)}
			<p className="mt-auto text-balance pt-5 pb-2 text-ink-soft text-small">
				{m.window_password_only_here()}
			</p>
		</Asking>
	);
}

/** Where the Server is, who somebody is, and the Secret Key. */
function SignIn({
	account,
	onDone,
	onCancel,
}: {
	/** An Account that this browser knows and that has to sign in again. */
	account?: Partial<{ serverUrl: string; email: string }> | null;
	onDone?: () => void;
	/** Back to an Account that is there already. */
	onCancel?: () => void;
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const attempt = useAttempt();
	const [step, setStep] = useState(1);
	const [known, setKnown] = useState(() =>
		account
			? { address: account.serverUrl ?? "", email: account.email ?? "" }
			: readKnown(),
	);
	const [allowsHttp, setAllowsHttp] = useState(false);
	const [masterPassword, setMasterPassword] = useState("");
	const [secretKey, setSecretKey] = useState("");
	const [error, setError] = useState<string>();
	/** The whole address of the Server that has answered. Only its host is ever shown. */
	const [serverUrl, setServerUrl] = useState("");
	const { address, email } = known;
	const typed = readServerAddress(address);
	const needsConsent = typed !== null && isRemoteHttpServer(typed.url);

	const know = (next: Partial<Known>) => {
		setError(undefined);
		setKnown({ ...known, ...next });
	};
	const goTo = (next: number) => {
		const remembered: Known = { address: typed?.url ?? "", email };
		localStorage.setItem(REMEMBERED, JSON.stringify(remembered));
		setError(undefined);
		setStep(next);
	};
	const next = () =>
		attempt.run(async () => {
			if (step === 1) {
				if (typed?.pin) return setError(m.server_pair_in_desktop());
				const answer = await runtime
					.findServer({ address, insecureTransportConfirmed: allowsHttp })
					.catch(() => null);
				if (answer?.type === "found") {
					setServerUrl(answer.serverUrl);
					return goTo(2);
				}
				if (answer?.type !== "closed") return setError(m.server_step_nobody());
				return setError(
					answer.hasSecret
						? m.closed_refused()
						: typed?.hasSecondPart
							? m.closed_cut_off()
							: m.closed_part_missing(),
				);
			}
			if (step === 2) {
				if (!/^\S+@\S+$/.test(email.trim()))
					return setError(m.sign_in_email_invalid());
				return goTo(3);
			}
			if (!hasOnlyKeySigns(secretKey, SECRET_KEY))
				return setError(m.key_mistyped());
			try {
				await runtime.signIn({
					serverUrl,
					email: email.trim().toLowerCase(),
					masterPassword,
					secretKey,
					insecureTransportConfirmed: allowsHttp,
				});
				localStorage.removeItem(REMEMBERED);
				onDone?.();
			} catch (cause) {
				setError(
					cause instanceof RuntimeRequestError &&
						cause.code === "CREDENTIALS_REJECTED"
						? m.sign_in_wrong()
						: errorText(cause),
				);
			}
		});

	const pages: Record<
		number,
		{ title: string; text: ReactNode; fields: ReactNode; isReady: boolean }
	> = {
		1: {
			title: m.server_step_title(),
			text: m.server_step_text(),
			isReady: address.trim() !== "" && (!needsConsent || allowsHttp),
			fields: (
				<>
					<Field label={m.server_step_address()} error={error} isTall>
						<Input
							autoFocus
							inputMode="url"
							autoCapitalize="off"
							autoComplete="off"
							spellCheck={false}
							placeholder={m.server_step_placeholder()}
							value={address}
							onValueChange={(address) => {
								know({ address });
								// Whoever said yes meant the address that stood there.
								setAllowsHttp(false);
							}}
						/>
					</Field>
					{needsConsent && (
						// biome-ignore lint/a11y/noLabelWithoutControl: the switch inside is one
						<label className="flex cursor-pointer items-start gap-3 rounded-in bg-quiet px-4 py-3 text-small">
							<span className="flex-1">
								<b className="block font-medium">
									{m.auth_insecure_http_confirmation_label()}
								</b>
								<span className="text-pretty text-ink-soft">
									{m.auth_insecure_http_confirmation_description()}
								</span>
							</span>
							<Switch checked={allowsHttp} onCheckedChange={setAllowsHttp} />
						</label>
					)}
				</>
			),
		},
		2: {
			title: m.window_sign_in_title(),
			text: typed && new URL(typed.url).host,
			isReady: email.trim() !== "" && masterPassword !== "",
			fields: (
				<>
					<Field label={m.sign_in_email()} error={error} isTall>
						<Input
							autoFocus={email === ""}
							type="email"
							autoComplete="username"
							value={email}
							onValueChange={(email) => know({ email })}
						/>
					</Field>
					<Field label={m.master_password()} isTall>
						<SecretInput
							autoFocus={email !== ""}
							autoComplete="current-password"
							value={masterPassword}
							onValueChange={setMasterPassword}
						/>
					</Field>
				</>
			),
		},
		3: {
			title: m.sign_in_key_title(),
			text: email,
			isReady: isComplete(secretKey, SECRET_KEY),
			fields: (
				<KeyField
					autoFocus
					label={m.kit_secret_key()}
					prefix={SECRET_KEY.prefix}
					groups={SECRET_KEY.groups}
					value={secretKey}
					error={error}
					onChange={(key) => {
						setError(undefined);
						setSecretKey(key);
					}}
				/>
			),
		},
	};
	const page = pages[step];
	if (page === undefined) return null;
	return (
		<Asking
			isDoor
			title={page.title}
			text={page.text}
			step={{ at: step, label: m.window_steps({ step }) }}
			className="min-h-105"
		>
			<form
				className="flex flex-1 flex-col gap-2 text-left"
				onSubmit={(event) => {
					event.preventDefault();
					void next();
				}}
			>
				{page.fields}
				<div className="mt-auto flex justify-between pt-5 pb-0.5">
					{step > 1 || onCancel ? (
						<Button
							variant="quiet"
							disabled={attempt.isRunning}
							className="-ml-press"
							onClick={() => (step > 1 ? goTo(step - 1) : onCancel?.())}
						>
							{m.ui_back()}
						</Button>
					) : (
						<span />
					)}
					<Button
						type="submit"
						variant="main"
						busy={attempt.isRunning && m.sign_in_busy()}
						disabled={!page.isReady}
					>
						{step === 3 ? m.sign_in_action() : m.outside_continue()}
					</Button>
				</div>
			</form>
		</Asking>
	);
}

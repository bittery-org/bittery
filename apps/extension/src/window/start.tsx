import {
	hasOnlyKeySigns,
	isComplete,
	SECRET_KEY,
	useAttempt,
} from "@bittery/app/for-extension";
import { RuntimeRequestError } from "@bittery/client-runtime/client";
import { errorText } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { createApiClientForServer } from "@bittery/shared/api-client-factory";
import { isRemoteHttpServer } from "@bittery/shared/server-transport-policy";
import { normalizeServerUrl } from "@bittery/shared/server-url";
import {
	Button,
	Field,
	Input,
	KeyField,
	SecretInput,
	Switch,
} from "@bittery/ui";
import { type ReactNode, useState } from "react";
import { useI18n } from "@/providers/i18n-provider";
import { Door } from "./frame";

/** The window closes when somebody looks for their kit. What is no secret is still there afterwards. */
const REMEMBERED = "bittery_window_start";

interface Known {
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

/** Where the Server is, who somebody is, and the Secret Key. */
export function Start({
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
	const { address, email } = known;
	const serverUrl = normalizeServerUrl(address, {
		operatorEnabled: true,
		accountConfirmed: true,
	});
	const needsConsent = serverUrl !== null && isRemoteHttpServer(serverUrl);

	const know = (next: Partial<Known>) => {
		setError(undefined);
		setKnown({ ...known, ...next });
	};
	const goTo = (next: number) => {
		localStorage.setItem(REMEMBERED, JSON.stringify(known));
		setError(undefined);
		setStep(next);
	};
	const next = () =>
		attempt.run(async () => {
			if (serverUrl === null) return setError(m.server_step_nobody());
			if (step === 1) {
				try {
					await createApiClientForServer(serverUrl, undefined, {
						insecureTransportConfirmed: allowsHttp,
						clientPlatform: "extension",
					}).meta.get();
				} catch {
					return setError(m.server_step_nobody());
				}
				return goTo(2);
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
							placeholder={m.server_step_placeholder()}
							value={address}
							onValueChange={(address) => know({ address })}
						/>
					</Field>
					{needsConsent && (
						// biome-ignore lint/a11y/noLabelWithoutControl: the switch inside is one
						<label className="flex cursor-pointer items-start gap-3 rounded-in bg-quiet px-4 py-3 text-small">
							<span className="flex-1">
								{m.auth_insecure_http_confirmation_label()}
							</span>
							<Switch checked={allowsHttp} onCheckedChange={setAllowsHttp} />
						</label>
					)}
				</>
			),
		},
		2: {
			title: m.window_sign_in_title(),
			text: serverUrl && new URL(serverUrl).host,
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
					isTall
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
		<Door
			title={page.title}
			text={page.text}
			step={{ at: step, label: m.window_steps({ step }) }}
		>
			<form
				className="flex flex-1 flex-col gap-2.5"
				onSubmit={(event) => {
					event.preventDefault();
					void next();
				}}
			>
				{page.fields}
				<div className="mt-auto flex justify-between pt-5">
					{step > 1 || onCancel ? (
						<Button
							variant="quiet"
							size="big"
							disabled={attempt.isRunning}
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
						size="big"
						busy={attempt.isRunning && m.sign_in_busy()}
						disabled={!page.isReady}
					>
						{step === 3 ? m.sign_in_action() : m.outside_continue()}
					</Button>
				</div>
			</form>
		</Door>
	);
}

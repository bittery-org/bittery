import {
	pauseAfter,
	useAttempt,
	usePause,
	wayOf,
} from "@bittery/app/for-extension";
import { transportErrorCode } from "@bittery/client-runtime/client";
import {
	deriveActiveAccountDisplayIdentity,
	errorText,
	isCancelled,
} from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { Avatar, Button, cn, toast } from "@bittery/ui";
import { IconChevronDown, IconFingerprint } from "@bittery/ui/icons";
import { type ReactNode, useRef, useState } from "react";
import { useI18n } from "@/providers/i18n-provider";
import { AccountMenu } from "./account-menu";
import { tellApp, useApp } from "./app";
import { Door } from "./frame";

/** The desktop app opens it, unless it does not have the Account or cannot open it here. */
export function Locked({ onAddAccount }: { onAddAccount: () => void }) {
	const { accounts, accountId, waitingReason } = useRuntimeSession();
	const app = useApp();
	const { inDesktopApp } =
		accounts.find((it) => it.accountId === accountId) ?? {};
	const isHere =
		!inDesktopApp ||
		(inDesktopApp === "unlocked" &&
			(app?.hasRefused || waitingReason === "reauthenticationRequired"));
	return isHere ? (
		<WithPassword onAddAccount={onAddAccount} />
	) : (
		<WithApp
			onAddAccount={onAddAccount}
			isOpenThere={inDesktopApp === "unlocked"}
		/>
	);
}

function WithApp({
	onAddAccount,
	isOpenThere,
}: {
	onAddAccount: () => void;
	isOpenThere: boolean;
}) {
	const { m } = useI18n();
	const biometrics = useApp()?.biometrics ?? null;
	const unlock = (withBiometrics: boolean) =>
		void tellApp({ type: "unlock", withBiometrics });
	const hasFinger = biometrics !== null && !isOpenThere;
	return (
		<Who
			text={
				!hasFinger
					? m.window_app_text_password()
					: biometrics.kind === "touchId"
						? m.window_app_text_touch()
						: m.window_app_text_way({ way: wayOf(biometrics, m) })
			}
			onAddAccount={onAddAccount}
		>
			<div className="mt-auto grid gap-1.5">
				<Button
					// biome-ignore lint/a11y/noAutofocus: the window asks for nothing else
					autoFocus
					variant="main"
					size="big"
					className="h-11"
					onClick={() => unlock(hasFinger)}
				>
					{hasFinger && <IconFingerprint />}
					{hasFinger
						? wayOf(biometrics, m)
						: isOpenThere
							? m.unlock_action()
							: m.window_app_password()}
				</Button>
				{hasFinger && (
					<Button variant="quiet" onClick={() => unlock(false)}>
						{m.window_app_password()}
					</Button>
				)}
			</div>
		</Who>
	);
}

function WithPassword({ onAddAccount }: { onAddAccount: () => void }) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const session = useRuntimeSession();
	const input = useRef<HTMLInputElement>(null);
	const [problem, setProblem] = useState<string | null>(null);
	const attempt = useAttempt();
	const pause = usePause(() => setProblem(null));
	const isPaused = pause.secondsLeft > 0;
	const { accountId, waitingReason } = session;
	const isEnded = waitingReason === "reauthenticationRequired";

	const unlock = () =>
		attempt.run(async () => {
			const masterPassword = input.current?.value ?? "";
			if (accountId === null) return;
			if (masterPassword === "") return setProblem(m.master_password_missing());
			try {
				await runtime.quickUnlock({ accountId, masterPassword });
			} catch (error) {
				if (isCancelled(error)) return;
				// The Account is gone from here, and this page with it.
				if (transportErrorCode(error) === "ACCOUNT_LOCKED")
					return void toast.error(errorText(error));
				input.current?.select();
				const seconds = pauseAfter(error);
				if (seconds !== null) {
					pause.start(seconds);
					return setProblem(m.unlock_pause());
				}
				const isWrong = transportErrorCode(error) === "CREDENTIALS_REJECTED";
				setProblem(isWrong ? m.unlock_wrong() : errorText(error));
			}
		});

	return (
		<Who
			onAddAccount={onAddAccount}
			text={
				<span
					role={problem ? "alert" : undefined}
					className={cn(problem && "text-danger-ink")}
				>
					{problem ??
						(isEnded ? m.unlock_session_ended() : m.window_locked_text())}
					{isPaused &&
						` ${m.unlock_pause_seconds({ seconds: pause.secondsLeft })}`}
				</span>
			}
		>
			<form
				className="relative mt-auto"
				onSubmit={(event) => {
					event.preventDefault();
					void unlock();
				}}
			>
				{/* Nothing but the browser holds what is written here, and only until it is sent. */}
				<input
					ref={input}
					type="password"
					autoComplete="current-password"
					// biome-ignore lint/a11y/noAutofocus: the window asks for nothing else
					autoFocus
					aria-label={m.master_password()}
					placeholder={m.master_password()}
					disabled={isPaused}
					onInput={() => setProblem(null)}
					className="h-12 w-full rounded-full bg-search pr-28 pl-5 shadow-search outline-none placeholder:text-ink-quiet focus-visible:shadow-[var(--shadow-search),0_0_0_1.5px_var(--color-brand)]"
				/>
				<Button
					type="submit"
					variant="main"
					size="big"
					busy={attempt.isRunning && m.unlock_busy()}
					disabled={isPaused}
					className="absolute top-1.5 right-1.5"
				>
					{isEnded ? m.sign_in_action() : m.unlock_action()}
				</Button>
			</form>
		</Who>
	);
}

/** Who it is, and which Server they belong to. */
function Who({
	text,
	onAddAccount,
	children,
}: {
	text: ReactNode;
	onAddAccount: () => void;
	children: ReactNode;
}) {
	const { m } = useI18n();
	const identity = deriveActiveAccountDisplayIdentity(useRuntimeSession());
	const name = identity?.name || identity?.email || "";
	return (
		<Door
			picture={<Avatar name={name} className="mb-4 size-14 text-[1.25rem]" />}
			title={m.unlock_greeting({ name: name.split(" ")[0] ?? "" })}
			text={text}
		>
			{children}
			<div className="mt-3.5 text-center">
				<AccountMenu
					trigger={
						<span className="inline-flex h-tap items-center gap-1.5 rounded-full px-3 text-ink-quiet text-small hover:bg-hover">
							{identity?.serverUrl && new URL(identity.serverUrl).host}
							<IconChevronDown className="size-3.5" />
						</span>
					}
					onAdd={onAddAccount}
				/>
			</div>
		</Door>
	);
}

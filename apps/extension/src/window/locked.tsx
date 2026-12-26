import { pauseAfter, useAttempt, usePause } from "@bittery/app/for-extension";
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
import { useI18n } from "@bittery/i18n/react";
import { Avatar, Button, cn, toast } from "@bittery/ui";
import { IconChevronDown } from "@bittery/ui/icons";
import { type ReactNode, useRef, useState } from "react";
import { AccountMenu } from "./account-menu";
import { useIsOpenedByApp } from "./app";
import { Asking } from "./frame";
import { MasterPassword } from "./master-password";
import { OpenInApp } from "./open-in-app";

export function Locked({ onAddAccount }: { onAddAccount: () => void }) {
	const { accounts, accountId } = useRuntimeSession();
	const account = accounts.find((it) => it.accountId === accountId);
	if (!useIsOpenedByApp(account))
		return <WithPassword onAddAccount={onAddAccount} />;
	return (
		<OpenInApp account={account}>
			{(text, buttons) => (
				<Who text={text} onAddAccount={onAddAccount}>
					{buttons}
				</Who>
			)}
		</OpenInApp>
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
			className="min-h-94"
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
				onSubmit={(event) => {
					event.preventDefault();
					void unlock();
				}}
			>
				{/* Nothing but the browser holds what is written here, and only until it is sent. */}
				<MasterPassword
					ref={input}
					autoComplete="current-password"
					autoFocus
					disabled={isPaused}
					onInput={() => setProblem(null)}
					action={isEnded ? m.sign_in_action() : m.unlock_action()}
					busy={attempt.isRunning && m.unlock_busy()}
				/>
			</form>
		</Who>
	);
}

/** Who it is, and which Server they belong to. */
function Who({
	text,
	onAddAccount,
	className = "min-h-105",
	children,
}: {
	text: ReactNode;
	onAddAccount: () => void;
	className?: string;
	children: ReactNode;
}) {
	const { m } = useI18n();
	const identity = deriveActiveAccountDisplayIdentity(useRuntimeSession());
	const name = identity?.name || identity?.email || "";
	return (
		<Asking
			isDoor
			picture={<Avatar name={name} className="size-16 text-title" />}
			title={m.unlock_greeting({ name: name.split(" ")[0] ?? "" })}
			text={text}
			className={className}
		>
			{children}
			<div className="mt-auto pt-3">
				<AccountMenu
					trigger={
						<Button
							render={<span />}
							variant="quiet"
							className="font-medium text-small"
						>
							{identity?.serverUrl && new URL(identity.serverUrl).host}
							<IconChevronDown />
						</Button>
					}
					onAdd={onAddAccount}
				/>
			</div>
		</Asking>
	);
}

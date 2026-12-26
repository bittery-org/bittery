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
import {
	Avatar,
	announce,
	Button,
	cn,
	Menu,
	MenuContent,
	MenuItem,
	MenuSeparator,
	MenuTrigger,
	matches,
	toast,
	Wordmark,
} from "@bittery/ui";
import { IconFingerprint, IconLogOut } from "@bittery/ui/icons";
import { Link, useNavigate } from "@tanstack/react-router";
import { useEffect, useRef, useState } from "react";
import { useBiometrics, wayOf } from "../account/biometrics";
import { LogOutQuestion } from "../account/log-out-question";
import { openOthers, sayWhoIsLocked } from "../account/open-others";
import { OtherAccounts } from "../account/other-accounts";
import { sayStateOf } from "../frame/state-of";
import { useFieldTravel } from "./field-travel";
import { LeaveAccountQuestion } from "./leave-account-question";
import {
	OutsideFoot,
	outsideGround,
	QuietLinks,
	quietLink,
} from "./outside-page";
import { SleepingRows } from "./sleeping-rows";
import { useAttempt } from "./use-attempt";
import { pauseAfter, usePause } from "./use-pause";

/** From here on it is probably no slip of the finger. */
const STUBBORN_TRIES = 3;
/** A longer pause is shown in minutes. */
const SHOWN_IN_SECONDS = 90;

/** Somebody Bittery knows. The field is the one that later holds the search, and the list sleeps below. */
export function UnlockPage({
	said,
	onOpen,
	onAddAccount,
}: {
	/** Why somebody has to unlock, if it is not just the lock. */
	said?: string;
	/** Core has stored everything that the next visit needs. */
	onOpen?: () => void;
	/** Leads to the sign-in for one more Account, if this app keeps several. */
	onAddAccount?: () => void;
}) {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const session = useRuntimeSession();
	const { accountId, waitingReason, offline } = session;
	const identity = deriveActiveAccountDisplayIdentity(session);
	const [problem, setProblem] = useState<string | null>(null);
	const [isRested, setIsRested] = useState(false);
	const [isLeaving, setIsLeaving] = useState(false);
	const navigate = useNavigate();
	const [hasWritten, setHasWritten] = useState(false);
	const { data: biometrics } = useBiometrics();
	const own = biometrics?.accounts.find((it) => it.accountId === accountId);
	const way = biometrics ? wayOf(biometrics.hardware, m) : "";
	// Whoever has begun to write wants to send what they wrote.
	const isWithFinger =
		own?.enabled === true &&
		own.failure === null &&
		problem === null &&
		!hasWritten;
	const unlocking = useAttempt();
	const tries = useRef(0);
	const field = useRef<HTMLDivElement>(null);
	const input = useRef<HTMLInputElement>(null);
	const panel = useRef<HTMLDivElement>(null);
	const pause = usePause(() => {
		setProblem(null);
		setIsRested(true);
	});
	const isPaused = pause.secondsLeft > 0;
	useEffect(() => {
		if (isRested) input.current?.focus();
	}, [isRested]);
	useFieldTravel("lock", () => field.current);
	const greeting = useGreeting(identity?.name || identity?.email || "");

	const refuse = (text: string) => {
		setProblem(text);
		input.current?.select();
		if (!matches("calm"))
			panel.current?.animate(
				[0, -6, 5, -3, 1, 0].map((x) => ({ transform: `translateX(${x}px)` })),
				{ duration: 260 },
			);
	};

	const unlockWithFinger = () =>
		unlocking.run(async () => {
			if (!biometrics || accountId === null) return;
			const accountIds = biometrics.accounts
				.filter((it) => it.failure === null)
				.map((it) => it.accountId);
			try {
				const answers = await runtime.biometricUnlock({
					accountIds,
					promptMessage: m.unlock_biometric_prompt(),
				});
				const mine = answers.find((it) => it.accountId === accountId);
				if (mine?.failure === "cancelled") return;
				if (mine?.failure !== null) return refuse(m.unlock_biometric_failed());
				announce(m.unlock_done());
				onOpen?.();
				sayWhoIsLocked(runtime, accountId, m);
			} catch (error) {
				if (!isCancelled(error)) refuse(errorText(error));
			}
		});

	const unlock = () =>
		unlocking.run(async () => {
			const masterPassword = input.current?.value ?? "";
			if (accountId === null) return;
			if (masterPassword === "") return refuse(m.master_password_missing());
			try {
				await runtime.quickUnlock({ accountId, masterPassword });
				announce(m.unlock_done());
				onOpen?.();
				// The page does not wait for the others.
				if (onAddAccount)
					void openOthers(runtime, accountId, masterPassword, m);
			} catch (error) {
				// A lock was faster. The page stays what it is.
				if (isCancelled(error)) return;
				const seconds = pauseAfter(error);
				if (seconds !== null) {
					setIsRested(false);
					pause.start(seconds);
					if (input.current) input.current.value = "";
					return refuse(m.unlock_pause());
				}
				const code = transportErrorCode(error);
				// The Account is gone from here, and this page with it.
				if (code === "ACCOUNT_DELETED" || code === "ACCOUNT_LOCKED")
					return void toast.error(errorText(error));
				if (code !== "CREDENTIALS_REJECTED") return refuse(errorText(error));
				tries.current += 1;
				refuse(
					waitingReason === "reauthenticationRequired"
						? m.unlock_wrong_ended()
						: tries.current < STUBBORN_TRIES
							? m.unlock_wrong()
							: m.unlock_wrong_again(),
				);
			}
		});

	return (
		<main
			data-leaves
			className={cn(outsideGround, "relative min-h-dvh overflow-clip")}
		>
			<SleepingRows />
			<div
				data-arrives
				className="flex h-(--frame-top) items-center justify-center text-brand"
			>
				<Wordmark className="h-6 w-auto translate-y-[6%]" />
			</div>
			<div className="absolute inset-x-0 top-[clamp(5.5rem,15dvh,10rem)] mx-auto w-[min(26rem,100%-2.5rem)] phone:w-[calc(100%-4.5rem)] text-center low:top-[clamp(3.5rem,13dvh,7rem)] phone:top-[14dvh]">
				<div ref={panel}>
					<div data-arrives className="mb-7 grid justify-items-center low:mb-5">
						<Avatar
							name={identity?.name || identity?.email || ""}
							className="mb-5 size-18 text-[1.5rem] low:mb-4 low:size-16"
						/>
						<h1 className="font-semibold text-hero leading-[1.2] tracking-hero [overflow-wrap:anywhere]">
							{greeting}
						</h1>
						<p
							className={cn(
								"mt-1 min-h-5.5 text-balance text-row leading-5.5",
								problem ? "text-danger-ink" : "text-ink-quiet",
							)}
						>
							<span
								// A new element each time, so that a screen reader hears the same sentence twice.
								key={`${problem}${tries.current}`}
								role={problem ? "alert" : undefined}
								data-testid="unlock-said"
							>
								{problem ??
									(isRested ? m.unlock_pause_over() : said) ??
									(waitingReason === "reauthenticationRequired"
										? m.unlock_session_ended()
										: own?.enabled && own.failure === "passwordRequired"
											? m.unlock_password_due({ way })
											: !isWithFinger
												? offline?.completeAt
													? sayStateOf(
															offline.completeAt,
															m.unlock_offline,
															m.unlock_offline_day,
														)
													: m.unlock_locked()
												: biometrics?.hardware.kind === "touchId"
													? m.unlock_touch_text()
													: m.unlock_biometric_text({ way }))}
							</span>
							{/* Outside of what is read out, or a screen reader would count along. */}
							{isPaused && (
								<span data-testid="unlock-pause" className="tabular-nums">
									{" "}
									{pause.secondsLeft > SHOWN_IN_SECONDS
										? m.unlock_pause_minutes({
												minutes: Math.ceil(pause.secondsLeft / 60),
											})
										: m.unlock_pause_seconds({ seconds: pause.secondsLeft })}
								</span>
							)}
						</p>
					</div>
					<form
						method="post"
						data-testid="unlock-form"
						onSubmit={(event) => {
							event.preventDefault();
							void unlock();
						}}
						className="relative"
					>
						<div
							ref={field}
							className="flex h-14 items-center rounded-full bg-well pr-32 pl-5 shadow-well focus-within:shadow-[var(--shadow-well),0_0_0_1px_var(--color-line-strong)] has-disabled:opacity-50 phone:pr-5"
						>
							{/* Nothing but the browser holds what is written here, and only until it is sent. */}
							<input
								ref={input}
								id="password"
								type="password"
								autoComplete="current-password"
								// biome-ignore lint/a11y/noAutofocus: the page asks for nothing else
								autoFocus
								aria-label={m.master_password()}
								aria-invalid={problem ? true : undefined}
								placeholder={m.master_password()}
								disabled={isPaused}
								onInput={({ currentTarget }) => {
									setHasWritten(currentTarget.value !== "");
									setProblem(null);
									setIsRested(false);
								}}
								className="h-full w-full bg-transparent text-left outline-none not-placeholder-shown:font-mono not-placeholder-shown:font-quiet not-placeholder-shown:text-title not-placeholder-shown:tracking-caps placeholder:text-ink-quiet placeholder:opacity-100 focus-visible:outline-none"
							/>
						</div>
						<Button
							type={isWithFinger ? "button" : "submit"}
							onClick={isWithFinger ? () => void unlockWithFinger() : undefined}
							variant="main"
							size="big"
							busy={unlocking.isRunning && m.unlock_busy()}
							disabled={isPaused}
							data-arrives
							data-testid={isWithFinger ? "unlock-biometric" : "unlock-submit"}
							className="absolute top-2.5 right-2 phone:static phone:mt-3 phone:h-12 phone:w-full phone:text-row"
						>
							{isWithFinger && <IconFingerprint />}
							{isWithFinger ? way : m.unlock_action()}
						</Button>
					</form>
					<div data-arrives>
						<QuietLinks className="mt-5 justify-center gap-7">
							<Link to="/recover" className={quietLink}>
								{m.master_password_forgot()}
							</Link>
							{onAddAccount ? (
								<Menu>
									<MenuTrigger
										data-testid="use-different-account"
										className={quietLink}
									>
										{m.unlock_other_account()}
									</MenuTrigger>
									<MenuContent align="center">
										<OtherAccounts
											onAdd={onAddAccount}
											onChoose={(choose) => {
												choose();
												// Nobody has to open that one any more.
												if (
													runtime.session().getSnapshot().state === "unlocked"
												)
													onOpen?.();
											}}
										/>
										<MenuSeparator />
										<MenuItem onClick={() => setIsLeaving(true)} isDangerous>
											<IconLogOut />
											{m.account_remove_here()}
										</MenuItem>
									</MenuContent>
								</Menu>
							) : (
								<button
									type="button"
									onClick={() => setIsLeaving(true)}
									data-testid="use-different-account"
									className={quietLink}
								>
									{m.unlock_other_account()}
								</button>
							)}
						</QuietLinks>
					</div>
				</div>
			</div>
			<div data-arrives>
				<OutsideFoot className="absolute inset-x-0 bottom-5" />
			</div>
			{onAddAccount ? (
				<LogOutQuestion
					open={isLeaving}
					onOpenChange={setIsLeaving}
					onDone={() => void navigate({ to: "/login" })}
				/>
			) : (
				<LeaveAccountQuestion
					open={isLeaving}
					onOpenChange={setIsLeaving}
					accountId={accountId}
					email={identity?.email ?? ""}
				/>
			)}
		</main>
	);
}

function useGreeting(name: string): string {
	const { m } = useI18n();
	// It stays what it was when the page came: nobody wants a headline that changes on its own.
	const [hour] = useState(() => new Date().getHours());
	const first = { name: name.split(" ")[0] ?? "" };
	if (first.name === "") return m.unlock_locked();
	if (hour >= 5 && hour < 11) return m.unlock_greeting_morning(first);
	return hour >= 18
		? m.unlock_greeting_evening(first)
		: m.unlock_greeting(first);
}

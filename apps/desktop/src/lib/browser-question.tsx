import { useAttempt, useBiometrics, wayOf } from "@bittery/app";
import { useRuntimeSession } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Field, Question, SecretInput } from "@bittery/ui";
import { useCallback, useEffect, useState } from "react";
import type {
	BrowserQuestion,
	BrowserRefusal,
} from "../generated/tauri-commands";
import { answerBrowser, browserQuestion, listenBrowserAsks } from "./native";

/** What comes earlier was meant for something else. The app checks it as well. */
const READABLE_AFTER_MS = 700;

/** Only Desktop asks for proof of presence, for pairing or a particular WebAuthn request. */
export function BrowserAsks() {
	const [question, setQuestion] = useState<BrowserQuestion | null>(null);
	const { accounts, accountId } = useRuntimeSession();
	const look = useCallback(
		async () => setQuestion(await browserQuestion()),
		[],
	);
	useEffect(() => {
		void look();
		const listening = listenBrowserAsks(() => void look());
		return () => void listening.then((stop) => stop());
	}, [look]);
	// Even an in-process Server works. Only Desktop needs to reach it.
	const open = accounts
		.filter((account) => account.access === "unlocked")
		.sort(
			(one, other) =>
				Number(other.accountId === accountId) -
				Number(one.accountId === accountId),
		);
	if (question === null || open.length === 0) return null;
	if (question.twoAsked) return <TwoAsked key={question.id} id={question.id} />;
	const shown = question.passkey
		? open.filter((it) => it.accountId === question.passkey?.accountId)
		: open;
	if (!shown.length) return null;
	return <Ask key={question.id} question={question} accounts={shown} />;
}

/** So that a click that was meant for something else does not count. */
function useIsReadable(): boolean {
	const [isReadable, setIsReadable] = useState(false);
	useEffect(() => {
		const timer = setTimeout(() => setIsReadable(true), READABLE_AFTER_MS);
		return () => clearTimeout(timer);
	}, []);
	return isReadable;
}

/** Nobody can tell which of them was the browser of the person. Whoever has read this can try again. */
function TwoAsked({ id }: { id: string }) {
	const { m } = useI18n();
	const isReadable = useIsReadable();
	return (
		<Question
			open
			testId="browser-question"
			title={m.browser_asks_two_title()}
			description={m.browser_asks_two_text()}
			confirmLabel={m.understood()}
			isConfirmDisabled={!isReadable}
			staysOpen
			onConfirm={() =>
				void answerBrowser({
					id,
					accountIds: [],
					masterPassword: null,
					promptMessage: null,
				})
			}
		/>
	);
}

type Accounts = ReturnType<typeof useRuntimeSession>["accounts"];

function Ask({
	question: { id, browser, passkey },
	accounts,
}: {
	question: BrowserQuestion;
	accounts: Accounts;
}) {
	const { m } = useI18n();
	const { data: biometrics } = useBiometrics();
	const isReadable = useIsReadable();
	const attempt = useAttempt();
	const [password, setPassword] = useState("");
	const [refusal, setRefusal] = useState<BrowserRefusal | null>(null);
	const accountIds = accounts.map(({ accountId }) => accountId);
	const first = biometrics?.accounts.find(
		({ accountId }) => accountId === accountIds[0],
	);
	const hasFinger =
		!passkey &&
		first?.enabled === true &&
		!first.failure &&
		refusal !== "noFinger";
	const way = biometrics && hasFinger ? wayOf(biometrics.hardware, m) : null;
	const words: Partial<Record<BrowserRefusal, string>> = {
		wrongPassword: m.error_master_password_wrong(),
		tooManyTries: m.browser_asks_too_many(),
		noFinger: m.browser_asks_no_finger(),
		failed: m.browser_asks_failed(),
	};
	const say = (isYes: boolean) =>
		attempt.run(async () => {
			setRefusal(null);
			try {
				await answerBrowser({
					id,
					accountIds,
					masterPassword: isYes && !way ? password : null,
					promptMessage: isYes && way ? m.browser_asks_prompt() : null,
				});
			} catch (refusal) {
				setRefusal(refusal as BrowserRefusal);
				setPassword("");
			}
		});
	const problem = refusal ? words[refusal] : undefined;
	return (
		<Question
			open
			onOpenChange={(isOpen) => {
				if (!isOpen) void say(false);
			}}
			testId="browser-question"
			title={
				passkey
					? passkey.creating
						? m.ext_passkey_ask_create()
						: m.ext_passkey_ask_use()
					: m.browser_asks_title({
							browser: browser ?? m.browser_asks_unknown(),
						})
			}
			description={
				passkey
					? m.ext_passkey_ask_verify()
					: accounts.length === 1
						? m.browser_asks_text()
						: m.browser_asks_text_many({ count: accounts.length })
			}
			cancelLabel={m.browser_asks_no()}
			confirmLabel={
				passkey
					? m.outside_continue()
					: way
						? m.browser_asks_yes_with({ way })
						: m.browser_asks_yes()
			}
			isConfirmDisabled={!isReadable || (!way && password === "")}
			busy={
				attempt.isRunning &&
				(passkey ? m.outside_continue() : m.browser_asks_busy())
			}
			staysOpen
			onConfirm={() => void say(true)}
		>
			<div className="grid gap-3">
				{passkey && (
					<strong dir="ltr" className="break-all">
						{passkey.origin}
					</strong>
				)}
				<ul className="rounded-in bg-well px-3 py-2 text-small shadow-well">
					{accounts.map(({ accountId, displayIdentity }) => (
						<li key={accountId} className="truncate py-0.5">
							{displayIdentity?.email}
						</li>
					))}
				</ul>
				{way ? (
					problem && (
						<p role="alert" className="text-danger-ink text-small">
							{problem}
						</p>
					)
				) : (
					<Field
						label={m.master_password()}
						hint={
							accounts.length > 1
								? accounts[0]?.displayIdentity?.email
								: undefined
						}
						error={problem}
					>
						<SecretInput
							autoComplete="current-password"
							value={password}
							onValueChange={setPassword}
						/>
					</Field>
				)}
			</div>
		</Question>
	);
}

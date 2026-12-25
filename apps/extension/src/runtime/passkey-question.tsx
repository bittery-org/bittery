/**
 * The question about a passkey in the small window. It stands in the way of everything else there until
 * the person has decided, and the window closes afterwards.
 */

import type {
	PasskeyChoice,
	RuntimeClient,
} from "@bittery/client-runtime/client";
import { errorText } from "@bittery/client-runtime/presentation";
import {
	Button,
	Chooser,
	ChosenField,
	Field,
	SecretInput,
	Tile,
} from "@bittery/ui";
import { IconPasskey } from "@bittery/ui/icons";
import {
	type FormEvent,
	useEffect,
	useState,
	useSyncExternalStore,
} from "react";
import { useI18n } from "@/providers/i18n-provider";
import { useIsOpenedByApp, useIsReadable } from "@/window/app";
import { OpenInApp } from "@/window/open-in-app";
import type {
	AskedPasskey,
	PasskeyDecision,
	ToPasskeyWindow,
} from "./passkey-messages";

/** What a website asks right now. The function tells the document what the person decided. */
export interface OpenQuestion {
	asked: AskedPasskey;
	decide(decision: PasskeyDecision): void;
	/** Calls back when the master password was wrong. */
	onWrongPassword(listener: () => void): void;
}

/** `null` when nobody asks, and the window shows what it always shows. */
export function openQuestion(
	port: chrome.runtime.Port,
	close: () => void,
): Promise<OpenQuestion | null> {
	return new Promise((resolve) => {
		let wrongPassword = () => {};
		port.onMessage.addListener((message: ToPasskeyWindow) => {
			if (message.type === "wrongPassword") return wrongPassword();
			if (message.asked === null) return resolve(null);
			port.onDisconnect.addListener(close);
			resolve({
				asked: message.asked,
				decide: (decision) => port.postMessage(decision),
				onWrongPassword: (listener) => {
					wrongPassword = listener;
				},
			});
		});
		port.onDisconnect.addListener(() => resolve(null));
	});
}

type Client = Pick<
	RuntimeClient,
	"session" | "findPasskeys" | "findPasskeyPlaces" | "quickUnlock"
>;

export function PasskeyQuestionPage({
	client,
	question: { asked, decide, onWrongPassword },
	onCancel,
}: {
	client: Client;
	question: OpenQuestion;
	onCancel: () => void;
}) {
	const { m } = useI18n();
	const { origin, question } = asked;
	const isUse = question.kind === "use";
	const { accounts, accountId: selected } = useSnapshot(client);
	const locked = accounts.filter(({ access }) => access === "locked");
	const openAccounts = accounts.filter(({ access }) => access === "unlocked");
	const choices = useChoices(client, asked, openAccounts.length);
	// What the open Accounts do not have may be in a locked one.
	const toUnlock =
		openAccounts.length === 0 || choices?.length === 0
			? (locked.find(({ accountId }) => accountId === selected) ?? locked[0])
			: undefined;
	const isLocked = toUnlock !== undefined;
	const isOpenedByApp = useIsOpenedByApp(toUnlock);
	const canDecide = useIsReadable();
	const [chosen, setChosen] = useState(0);
	const [password, setPassword] = useState("");
	const [error, setError] = useState<string>();
	const [isBusy, setIsBusy] = useState(false);
	const asksForPassword = isLocked ? !isOpenedByApp : question.mustVerify;
	const choice = choices?.[chosen];

	useEffect(
		() =>
			onWrongPassword(() => {
				setIsBusy(false);
				setError(m.error_master_password_wrong());
			}),
		[onWrongPassword, m],
	);

	const submit = async (event: FormEvent) => {
		event.preventDefault();
		if (isBusy || !canDecide || isOpenedByApp) return;
		setError(undefined);
		if (toUnlock === undefined) {
			if (choice === undefined) return;
			setIsBusy(true);
			const masterPassword = question.mustVerify ? password : null;
			return decide({ type: "choose", choice, masterPassword });
		}
		setIsBusy(true);
		try {
			await client.quickUnlock({
				accountId: toUnlock.accountId,
				masterPassword: password,
			});
			// The same password proves the person to the website, right after.
			if (!question.mustVerify) setPassword("");
		} catch (error) {
			setError(errorText(error));
		} finally {
			setIsBusy(false);
		}
	};

	const host = new URL(origin).host;
	const all = choices ?? [];
	/** The Vault, and what tells it from another line that would look the same. */
	const noteOf = ({
		accountId,
		itemId,
		title,
		userName,
		vaultName,
	}: PasskeyChoice) => {
		const account = accounts.find((it) => it.accountId === accountId);
		const isOneOfTwo = all.some(
			(other) =>
				other.itemId !== itemId &&
				other.userName === userName &&
				other.vaultName === vaultName,
		);
		return [
			vaultName,
			all.some((other) => other.accountId !== accountId) &&
				account?.displayIdentity?.email,
			isOneOfTwo && itemId && title,
		]
			.filter(Boolean)
			.join(" · ");
	};
	const line = (choice: PasskeyChoice, index: number) => ({
		value: String(index),
		label:
			choice.itemId || isUse
				? choice.userName || choice.title
				: m.ext_passkey_ask_new_login(),
		note: noteOf(choice),
	});
	const options = all.map(line);
	const word = isUse ? m.ext_passkey_ask_account() : m.ext_passkey_ask_place();
	const isEmpty = !isLocked && choices?.length === 0;

	return (
		<form onSubmit={submit} className="flex flex-col gap-3 p-4">
			<header className="flex items-center gap-3">
				<Tile name={host} sign={<IconPasskey />} />
				<div className="min-w-0">
					<h1 className="font-strong text-value">
						{isUse ? m.ext_passkey_ask_use() : m.ext_passkey_ask_create()}
					</h1>
					<p className="break-all text-ink-soft text-small">{host}</p>
				</div>
			</header>
			{options.length > 0 && !isLocked && (
				<Field label={word}>
					<Chooser
						title={word}
						ask={word}
						options={options}
						value={String(chosen)}
						onChoose={(value) => setChosen(Number(value))}
						trigger={<ChosenField label={word} choice={options[chosen]} />}
					/>
				</Field>
			)}
			{isEmpty && (
				<p className="text-ink-soft text-small">
					{isUse ? m.ext_passkey_ask_none() : m.ext_passkey_ask_no_place()}
				</p>
			)}
			{isOpenedByApp && (
				<OpenInApp account={toUnlock}>
					{(text, buttons) => (
						<>
							<p className="text-ink-soft text-small">{text}</p>
							{buttons}
						</>
					)}
				</OpenInApp>
			)}
			{asksForPassword && !isEmpty && (
				<Field
					label={m.master_password()}
					hint={
						isLocked
							? accounts.length > 1
								? toUnlock.displayIdentity?.email
								: undefined
							: m.ext_passkey_ask_verify()
					}
					error={error}
				>
					<SecretInput
						autoFocus
						// To unlock the browser may help. To prove who sits here somebody has to type it.
						autoComplete={isLocked ? "current-password" : "new-password"}
						value={password}
						onValueChange={setPassword}
					/>
				</Field>
			)}
			{!isUse && !isLocked && !isEmpty && (
				<p className="text-ink-soft text-small">{m.ext_passkey_ask_after()}</p>
			)}
			<footer className="flex items-center gap-1">
				<Button
					variant="quiet"
					size="big"
					className="mr-auto"
					onClick={() => decide({ type: "browser" })}
				>
					{m.ext_passkey_ask_other_device()}
				</Button>
				<Button variant="quiet" size="big" onClick={onCancel}>
					{m.ext_passkey_cancel()}
				</Button>
				{!isEmpty && !isOpenedByApp && (
					<Button
						type="submit"
						variant="main"
						size="big"
						disabled={
							isBusy ||
							!canDecide ||
							(asksForPassword && password === "") ||
							(!isLocked && choice === undefined)
						}
					>
						{isLocked
							? m.auth_unlock_action_unlock()
							: isUse
								? m.vaults_signed_out_action_sign_in()
								: m.vaults_detail_items_form_action_create()}
					</Button>
				)}
			</footer>
		</form>
	);
}

function useSnapshot(client: Client) {
	const session = client.session();
	return useSyncExternalStore(session.subscribe, session.getSnapshot);
}

/** What the person can choose. It changes with every Account that opens. */
function useChoices(
	client: Client,
	{ origin, question }: AskedPasskey,
	openAccounts: number,
): PasskeyChoice[] | undefined {
	const [choices, setChoices] = useState<PasskeyChoice[]>();
	useEffect(() => {
		if (openAccounts === 0) return setChoices(undefined);
		const { rpId } = question;
		const found =
			question.kind === "use"
				? client.findPasskeys({ origin, rpId, allowed: question.allowed })
				: client.findPasskeyPlaces({
						origin,
						rpId,
						userName: question.userName,
					});
		let isCurrent = true;
		found.then(
			(choices) => isCurrent && setChoices(choices),
			() => isCurrent && setChoices([]),
		);
		return () => {
			isCurrent = false;
		};
	}, [client, origin, question, openAccounts]);
	return choices;
}

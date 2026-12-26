/**
 * The question about a passkey in the small window. It stands in the way of everything else there until
 * the person has decided, and the window closes afterwards.
 */

import type {
	PasskeyChoice,
	RuntimeClient,
} from "@bittery/client-runtime/client";
import { errorText } from "@bittery/client-runtime/presentation";
import { useI18n } from "@bittery/i18n/react";
import { getFaviconUrl } from "@bittery/shared/favicon";
import { Button, Chooser, cn, Tile } from "@bittery/ui";
import {
	type FormEvent,
	useEffect,
	useId,
	useRef,
	useState,
	useSyncExternalStore,
} from "react";
import { FaceSign } from "@/look/vault";
import { useIsOpenedByApp, useIsReadable } from "@/window/app";
import { ChosenRow } from "@/window/chosen-row";
import { Asking } from "@/window/frame";
import { MasterPassword } from "@/window/master-password";
import { OpenInApp } from "@/window/open-in-app";
import { useShownItems } from "@/window/shown-items";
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
	"session" | "items" | "findPasskeys" | "findPasskeyPlaces" | "quickUnlock"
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
	/** Nothing but the browser holds what is written here, and only until it is sent. */
	const password = useRef<HTMLInputElement>(null);
	const hintId = useId();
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
		const masterPassword = password.current?.value ?? "";
		if (asksForPassword && masterPassword === "")
			return setError(m.master_password_missing());
		setError(undefined);
		if (toUnlock === undefined) {
			if (choice === undefined) return;
			setIsBusy(true);
			return decide({
				type: "choose",
				choice,
				masterPassword: question.mustVerify ? masterPassword : null,
			});
		}
		setIsBusy(true);
		try {
			await client.quickUnlock({
				accountId: toUnlock.accountId,
				masterPassword,
			});
			// The same password proves the person to the website, right after.
			if (!question.mustVerify && password.current) password.current.value = "";
		} catch (error) {
			setError(errorText(error));
		} finally {
			setIsBusy(false);
		}
	};

	const host = new URL(origin).host;
	const { vaultOf, addressOf } = useShownItems(
		client,
		openAccounts.map(({ accountId }) => accountId),
	);
	/** Only of a login that is there already. The Server would learn of any other website. */
	const picture = (() => {
		const owner = accounts.find(
			({ accountId }) => accountId === choice?.accountId,
		);
		const address = choice && addressOf(choice);
		if (!address || !owner?.displayIdentity || owner.hidesWebsiteIcons)
			return null;
		const { serverUrl, pictureKey } = owner.displayIdentity;
		return getFaviconUrl(address, serverUrl, pictureKey);
	})();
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
		detail: noteOf(choice),
		sign: <FaceSign vault={vaultOf(choice)} look="tile" />,
		isTall: true,
	});
	const options = all.map(line);
	const word = isUse ? m.ext_passkey_ask_account() : m.ext_passkey_ask_place();
	const isEmpty = !isLocked && choices?.length === 0;

	const act = isLocked
		? m.auth_unlock_action_unlock()
		: isUse
			? m.vaults_signed_out_action_sign_in()
			: m.vaults_detail_items_form_action_create();
	const isReady = !isBusy && canDecide && (isLocked || choice !== undefined);
	const hint = asksForPassword
		? isLocked
			? accounts.length > 1 && toUnlock.displayIdentity?.email
			: m.ext_passkey_ask_verify()
		: !isUse && !isLocked && m.ext_passkey_ask_after();
	const below = error ?? hint;
	const quiet = "text-balance text-ink-soft";

	return (
		<form onSubmit={submit}>
			<Asking
				picture={
					<Tile
						name={host.replace(/^www\./, "")}
						picture={picture}
						className="size-16 text-secret"
					/>
				}
				title={isUse ? m.ext_passkey_ask_use() : m.ext_passkey_ask_create()}
				host={host}
			>
				<div className="grid gap-3">
					{options.length > 0 && !isLocked && (
						<Chooser
							title={word}
							ask={word}
							options={options}
							value={String(chosen)}
							onChoose={(value) => setChosen(Number(value))}
							trigger={<ChosenRow label={word} choice={options[chosen]} />}
						/>
					)}
					{isEmpty && (
						<p className={cn(quiet, "-mt-1")}>
							{isUse ? m.ext_passkey_ask_none() : m.ext_passkey_ask_no_place()}
						</p>
					)}
					{isOpenedByApp && (
						<OpenInApp account={toUnlock}>
							{(text, buttons) => (
								<>
									<p className={cn(quiet, "-mt-1 mb-1.5")}>{text}</p>
									{buttons}
								</>
							)}
						</OpenInApp>
					)}
					{asksForPassword && !isEmpty && (
						<MasterPassword
							ref={password}
							autoFocus
							// To unlock the browser may help. To prove who sits here somebody has to type it.
							autoComplete={isLocked ? "current-password" : "new-password"}
							aria-describedby={below ? hintId : undefined}
							onInput={() => setError(undefined)}
							action={act}
							isWrong={error !== undefined}
							isReady={isReady}
						/>
					)}
					{!asksForPassword && !isEmpty && !isOpenedByApp && (
						<Button
							type="submit"
							variant="main"
							size="wide"
							disabled={!isReady}
						>
							{act}
						</Button>
					)}
				</div>
				{below && !isEmpty && !isOpenedByApp && (
					<p
						id={hintId}
						role={error ? "alert" : undefined}
						className={cn("mt-2.5", quiet, error && "text-danger-ink")}
					>
						{below}
					</p>
				)}
				<footer className="mt-3 flex flex-wrap justify-center gap-1">
					<Button variant="quiet" onClick={() => decide({ type: "browser" })}>
						{m.ext_passkey_ask_other_device()}
					</Button>
					<Button variant="quiet" onClick={onCancel}>
						{m.ext_passkey_cancel()}
					</Button>
				</footer>
			</Asking>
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
	const [found, setFound] = useState<{
		in: number;
		choices: PasskeyChoice[];
	}>();
	useEffect(() => {
		if (openAccounts === 0) return setFound(undefined);
		const { rpId } = question;
		const search =
			question.kind === "use"
				? client.findPasskeys({ origin, rpId, allowed: question.allowed })
				: client.findPasskeyPlaces({
						origin,
						rpId,
						userName: question.userName,
					});
		let isCurrent = true;
		const say = (choices: PasskeyChoice[]) =>
			isCurrent && setFound({ in: openAccounts, choices });
		search.then(say, () => say([]));
		return () => {
			isCurrent = false;
		};
	}, [client, origin, question, openAccounts]);
	// With one more Account open nobody knows yet, and what is written in the window has to stay.
	return found?.in === openAccounts ? found.choices : undefined;
}

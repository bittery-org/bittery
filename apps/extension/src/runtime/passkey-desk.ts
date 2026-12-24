/**
 * The one question about a passkey that is open, between the website that asks and the small window
 * where the person decides. Core does the rest. Nothing of a question outlives its two ends.
 */

import type { RuntimeClient } from "@bittery/client-runtime/client";
import { transportErrorCode } from "@bittery/client-runtime/client";
import {
	type AskedPasskey,
	type PasskeyDecision,
	type PasskeyOutcome,
	type PasskeyQuestion,
	readQuestion,
	type ToPasskeyWindow,
} from "./passkey-messages";

type Port = Pick<
	chrome.runtime.Port,
	"postMessage" | "disconnect" | "onMessage" | "onDisconnect"
>;

type Client = Pick<
	RuntimeClient,
	| "session"
	| "findPasskeys"
	| "findPasskeyPlaces"
	| "usePasskey"
	| "createPasskey"
	| "recordActivity"
>;

export interface Website {
	origin: string;
	tabId: number;
}

/** More than any website needs, and little enough for a hostile one. */
const MAX_QUESTION_CHARACTERS = 64 * 1024;
const MAX_PORTS_OF_A_TAB = 4;
/** The browser may open the window and still show nothing, for example behind another one. */
const WINDOW_APPEARS_MS = 5_000;

export interface PasskeyDesk {
	serveWebsite(port: Port, website: Website): void;
	serveWindow(port: Port): void;
}

export function createPasskeyDesk(
	client: Client,
	/** Opens the small window over this tab. False when the browser does not. */
	openWindow: (tabId: number) => Promise<boolean>,
	windowAppearsMs = WINDOW_APPEARS_MS,
): PasskeyDesk {
	interface Open extends AskedPasskey {
		settle(outcome: PasskeyOutcome): void;
		signal: AbortSignal;
		window?: Port;
	}
	let open: Open | undefined;
	const portsOfTab = new Map<number, number>();

	/** Whether there is anything to decide. An address that Core refuses throws. */
	async function hasSomething({
		origin,
		question,
	}: AskedPasskey): Promise<boolean> {
		const accounts = await accountsOf(client);
		const { rpId } = question;
		if (question.kind === "create") {
			const { userName } = question;
			await client.findPasskeyPlaces({ origin, rpId, userName });
			return accounts.some(({ access }) => access !== "signedOut");
		}
		const { allowed } = question;
		const found = await client.findPasskeys({ origin, rpId, allowed });
		// What is in a locked Account shows only after the unlock.
		return (
			found.length > 0 || accounts.some(({ access }) => access === "locked")
		);
	}

	async function decide(
		asked: AskedPasskey,
		tabId: number,
		signal: AbortSignal,
	): Promise<PasskeyOutcome> {
		let settle = (_outcome: PasskeyOutcome) => {};
		const settled = new Promise<PasskeyOutcome>((resolve) => {
			settle = resolve;
		});
		signal.addEventListener("abort", () => settle({ type: "refused" }));
		const mine: Open = { ...asked, settle, signal };
		open = mine;
		let timer: ReturnType<typeof setTimeout> | undefined;
		try {
			if (!(await hasSomething(asked))) return { type: "browser" };
			if (signal.aborted) return { type: "refused" };
			if (!(await openWindow(tabId))) return { type: "browser" };
			timer = setTimeout(() => {
				if (mine.window === undefined) mine.settle({ type: "browser" });
			}, windowAppearsMs);
			return await settled;
		} catch {
			return { type: "browser" };
		} finally {
			clearTimeout(timer);
			open = undefined;
			// The window closes with its Port.
			mine.window?.disconnect();
		}
	}

	async function act(asked: Open, decision: PasskeyDecision): Promise<void> {
		if (decision.type === "browser") return asked.settle(decision);
		const { origin, question, signal } = asked;
		const { choice, masterPassword } = decision;
		const { accountId } = choice;
		void client.recordActivity(accountId).catch(() => {});
		try {
			asked.settle(
				await answerOf(
					client,
					question,
					origin,
					choice,
					masterPassword,
					signal,
				),
			);
		} catch (error) {
			if (transportErrorCode(error) === "CREDENTIALS_REJECTED")
				asked.window?.postMessage({
					type: "wrongPassword",
				} satisfies ToPasskeyWindow);
			else asked.settle({ type: "browser" });
		}
	}

	return {
		serveWebsite(port, { origin, tabId }) {
			const ports = (portsOfTab.get(tabId) ?? 0) + 1;
			if (ports > MAX_PORTS_OF_A_TAB) return port.disconnect();
			portsOfTab.set(tabId, ports);
			const gone = new AbortController();
			port.onDisconnect.addListener(() => {
				gone.abort();
				const left = (portsOfTab.get(tabId) ?? 1) - 1;
				if (left === 0) portsOfTab.delete(tabId);
				else portsOfTab.set(tabId, left);
			});
			let hasAsked = false;
			port.onMessage.addListener(async (message: unknown) => {
				if (hasAsked) return;
				hasAsked = true;
				const isSmall =
					JSON.stringify(message).length <= MAX_QUESTION_CHARACTERS;
				const question = isSmall ? readQuestion(message) : undefined;
				// Nobody can push a question away that a person looks at.
				const outcome: PasskeyOutcome =
					question === undefined || open !== undefined
						? { type: "browser" }
						: await decide({ origin, question }, tabId, gone.signal);
				if (!gone.signal.aborted) port.postMessage(outcome);
			});
		},
		serveWindow(port) {
			const asked = open;
			const { origin, question } = asked ?? {};
			port.postMessage({
				type: "asked",
				asked: origin && question ? { origin, question } : null,
			} satisfies ToPasskeyWindow);
			if (asked === undefined) return;
			asked.window = port;
			port.onMessage.addListener((decision: PasskeyDecision) => {
				if (asked === open) void act(asked, decision);
			});
			port.onDisconnect.addListener(() => {
				if (asked.window === port) asked.settle({ type: "refused" });
			});
		},
	};
}

async function answerOf(
	client: Client,
	question: PasskeyQuestion,
	origin: string,
	{
		accountId,
		itemId,
		vaultId,
		credentialId,
	}: Extract<PasskeyDecision, { type: "choose" }>["choice"],
	masterPassword: string | null,
	signal: AbortSignal,
): Promise<PasskeyOutcome> {
	const { challenge, rpId } = question;
	const common = { origin, challenge, rpId, masterPassword };
	if (question.kind === "use") {
		if (!itemId || !credentialId) return { type: "browser" };
		const asked = { ...common, itemId, credentialId };
		const assertion = await client.usePasskey(accountId, asked, { signal });
		return { type: "used", assertion };
	}
	const { rpName, userId, userName, userDisplayName, excluded } = question;
	const created = await client.createPasskey(
		accountId,
		{
			...common,
			rpName,
			userId,
			userName,
			userDisplayName,
			excluded,
			place: itemId ? { type: "login", itemId } : { type: "newLogin", vaultId },
		},
		{ signal },
	);
	return created === null ? { type: "exists" } : { type: "created", created };
}

/** Waits until Core has said which Accounts there are. */
function accountsOf(client: Client) {
	const session = client.session();
	return new Promise<ReturnType<typeof session.getSnapshot>["accounts"]>(
		(resolve) => {
			let stop: (() => void) | undefined;
			const look = () => {
				const { state, accounts } = session.getSnapshot();
				if (state === "loading") return false;
				resolve(accounts);
				stop?.();
				return true;
			};
			stop = session.subscribe(look);
			if (look()) stop();
		},
	);
}

/**
 * Answers a server that asks for a login before it shows a page. Core decides which logins belong to
 * exactly this server, and the person which one it gets. Nobody sends a second one by themselves.
 */

import type {
	LoginForPage,
	RuntimeClient,
} from "@bittery/client-runtime/client";
import { hasEncryption } from "../lib/address";
import { type Card, changePassword, placesIn, saveLogin } from "./save-desk";
import type {
	Credentials,
	FromBrowser,
	FromServerWindow,
	ServerQuestion,
	ToBrowser,
	ToServerWindow,
} from "./server-messages";
import { ready } from "./store";

type Port = Pick<
	chrome.runtime.Port,
	"postMessage" | "disconnect" | "onMessage" | "onDisconnect"
>;
type Client = Pick<
	RuntimeClient,
	| "session"
	| "items"
	| "findServerLogins"
	| "useServerLogin"
	| "setServerSignIn"
	| "suggestItemValues"
	| "createItem"
	| "trashItem"
	| "setLoginPassword"
>;

/** The browser may open the window and still show nothing, for example behind another one. */
const WINDOW_APPEARS_MS = 5_000;
/** The browser opens no window while the last one is still there. */
const WINDOW_CLOSES_MS = 1_000;
const SIGN_OF_LIFE_MS = 15_000;
/** From the click in the window until the page has asked again. */
const EXPECTED_FOR_MS = 30_000;

type Login = Pick<LoginForPage, "accountId" | "itemId"> & {
	guard?: import("@bittery/client-runtime/protocol").ItemEditGuard;
};

export interface ServerDesk {
	serveBrowser(port: Port): void;
	serveWindow(port: Port): void;
}

export function createServerDesk(
	client: Client,
	{
		openWindow,
		tell,
		activeAccount,
	}: {
		/** Opens the small window over this tab. False when the browser does not. */
		openWindow: (tabId: number) => Promise<boolean>;
		/** Says in the page what became of it, with the way back. */
		tell: (tabId: number, card: Card) => void;
		activeAccount: () => string | null;
	},
	{
		windowAppearsMs = WINDOW_APPEARS_MS,
		windowClosesMs = WINDOW_CLOSES_MS,
		signOfLifeMs = SIGN_OF_LIFE_MS,
		expectedForMs = EXPECTED_FOR_MS,
	} = {},
): ServerDesk {
	interface Open {
		question: ServerQuestion;
		settle(answer: FromServerWindow): void;
		window?: Port;
		/** Resolves once the window is gone. */
		closed?: Promise<void>;
	}
	/** The person sees one question at a time. */
	let open: Open | undefined;
	/** Where the browser asks in its own window now. */
	const waiting = new Map<number, string>();
	const expected = new Map<number, Login & { origin: string; until: number }>();

	/** `null` when nobody answers in the window. */
	async function ask(
		tabId: number,
		question: ServerQuestion,
		gone: AbortSignal,
	): Promise<FromServerWindow> {
		const browser: FromServerWindow = { type: "browser" };
		if (open !== undefined || gone.aborted) return browser;
		let settle = (_answer: FromServerWindow) => {};
		const settled = new Promise<FromServerWindow>((resolve) => {
			settle = resolve;
		});
		const mine: Open = { question, settle };
		open = mine;
		const leave = () => settle(browser);
		gone.addEventListener("abort", leave);
		let timer: ReturnType<typeof setTimeout> | undefined;
		try {
			if (!(await openWindow(tabId))) return browser;
			timer = setTimeout(() => {
				if (mine.window === undefined) leave();
			}, windowAppearsMs);
			return await settled;
		} finally {
			clearTimeout(timer);
			gone.removeEventListener("abort", leave);
			// Somebody may have closed it already.
			try {
				mine.window?.postMessage({ type: "over" } satisfies ToServerWindow);
			} catch {}
			if (mine.closed)
				await Promise.race([
					mine.closed,
					new Promise((resolve) => setTimeout(resolve, windowClosesMs)),
				]);
			open = undefined;
		}
	}

	const credentialsOf = async (
		{ accountId, itemId, guard }: Login,
		address: string,
	): Promise<Credentials> => {
		const { values } = await client.useServerLogin({
			...(guard && { guard }),
			accountId,
			itemId,
			address,
		});
		const text = (wanted: string) =>
			values.find(({ value }) => value === wanted)?.text ?? "";
		return { username: text("userName"), password: text("password") };
	};

	return {
		serveBrowser(port) {
			const gone = new AbortController();
			/** The last answer, and what happens once the server has taken it. */
			let given:
				| {
						login?: LoginForPage;
						isNew?: { userName: string; saves: boolean; place: number };
						after?: (confirmed: Client) => Promise<Card | null>;
				  }
				| undefined;
			let tabId = -1;

			const decide = async (
				address: string,
				realm: string,
			): Promise<Credentials | null> => {
				const { origin, host } = new URL(address);
				const accounts = await ready(client.session(), (it) =>
					it.state === "loading" ? undefined : it.accounts,
				);
				// Somebody who has to unlock first types it into the browser, or signs in from the window.
				if (!accounts.some(({ access }) => access === "unlocked")) return null;
				const { logins, own, place } = await client.findServerLogins({
					address: origin,
					accountId: activeAccount(),
				});
				const about = { host, realm, hasEncryption: hasEncryption(origin) };
				const before = given;
				given = undefined;

				const wish = expected.get(tabId);
				expected.delete(tabId);
				if (before === undefined) {
					const isMeant = wish?.origin === origin && Date.now() < wish.until;
					const meant = isMeant ? wish : own;
					const login = logins.find(
						({ accountId, itemId }) =>
							itemId === meant?.itemId && accountId === meant.accountId,
					);
					if (login) {
						const credentials = await credentialsOf(login, origin);
						given = { login };
						return credentials;
					}
				}
				if (before?.login) {
					const { login } = before;
					const { accountId } = login;
					// It would be refused again and again, and some servers lock whoever tries too often.
					const off = { accountId, address: origin, itemId: null };
					await client.setServerSignIn(off).catch(() => {});
					const answer = await ask(
						tabId,
						{ ...about, type: "refused", login },
						gone.signal,
					);
					if (answer.type !== "correct" || !login.canAddAddress) return null;
					const { password } = answer;
					given = {
						login,
						after: (confirmed) => changePassword(confirmed, login, password),
					};
					return { username: login.userName, password };
				}
				if (logins.length > 0 && !before) {
					const answer = await ask(
						tabId,
						{ ...about, type: "choose", logins },
						gone.signal,
					);
					const login =
						answer.type === "choose" ? logins[answer.login] : undefined;
					if (answer.type !== "choose" || !login) return null;
					const credentials = await credentialsOf(login, origin);
					const { accountId, itemId } = login;
					const isOwn = answer.byItself && about.hasEncryption;
					given = {
						login,
						after: async (confirmed) => {
							if (isOwn)
								await confirmed.setServerSignIn({
									...("guard" in login && { guard: login.guard }),
									accountId,
									address: origin,
									itemId,
								});
							return null;
						},
					};
					return credentials;
				}
				const places = place ? await placesIn(client, place.accountId) : [];
				const suggested = Math.max(
					places.findIndex(({ vaultId }) => vaultId === place?.vaultId),
					0,
				);
				const refused = before?.isNew ?? null;
				const answer = await ask(
					tabId,
					{ ...about, type: "new", places, suggested, refused },
					gone.signal,
				);
				if (answer.type !== "new") return null;
				const { username, password, saves } = answer;
				const goesTo = places[answer.place];
				given = {
					isNew: { userName: username, saves, place: answer.place },
					after: async (confirmed) =>
						saves && goesTo
							? saveLogin(
									confirmed,
									{ origin, userName: username, password },
									goesTo,
								)
							: null,
				};
				return { username, password };
			};

			port.onDisconnect.addListener(() => gone.abort());
			port.onMessage.addListener(async (message: FromBrowser) => {
				if (message.type === "letIn") {
					const { after } = given ?? {};
					given = undefined;
					waiting.delete(tabId);
					if (!after || gone.signal.aborted) return;
					// Undo is a separate choice. Only the write the person already
					// approved can use this response.
					let receipt: string | undefined = message.receipt;
					const attach = <T>(input: T) => {
						const token = receipt;
						receipt = undefined;
						return token ? { ...input, receipt: token } : input;
					};
					const card = await after({
						...client,
						createItem: (input) => client.createItem(attach(input)),
						setServerSignIn: (input) => client.setServerSignIn(attach(input)),
						setLoginPassword: (input) => client.setLoginPassword(attach(input)),
					}).catch(() => null);
					if (card && !message.redirected) tell(tabId, card);
					return;
				}
				tabId = message.tabId;
				const { address, realm } = message;
				const alive = setInterval(
					() => port.postMessage({ type: "wait" } satisfies ToBrowser),
					signOfLifeMs,
				);
				const credentials = await decide(address, realm).catch(() => null);
				clearInterval(alive);
				if (credentials) waiting.delete(tabId);
				else waiting.set(tabId, new URL(address).origin);
				if (!gone.signal.aborted)
					port.postMessage({ type: "answer", credentials } satisfies ToBrowser);
			});
		},
		serveWindow(port) {
			const say = (message: ToServerWindow) => port.postMessage(message);
			let mine: Open | undefined;
			port.onMessage.addListener((message: FromServerWindow) => {
				if (mine) {
					if (open === mine) mine.settle(message);
					return;
				}
				switch (message.type) {
					case "open":
						if (!open || open.window) return say({ type: "idle" });
						mine = open;
						mine.window = port;
						mine.closed = new Promise((resolve) =>
							port.onDisconnect.addListener(() => resolve()),
						);
						// Whoever closes the window wants the one of the browser.
						port.onDisconnect.addListener(() =>
							mine?.settle({ type: "browser" }),
						);
						return say({ type: "asked", question: mine.question });
					case "look":
						return say({
							type: "waiting",
							tabs: [...waiting].map(([tabId, origin]) => ({ tabId, origin })),
						});
					case "expect": {
						const { type: _, tabId, ...login } = message;
						const until = Date.now() + expectedForMs;
						expected.set(tabId, { ...login, until });
						return say({ type: "ready" });
					}
				}
			});
		},
	};
}

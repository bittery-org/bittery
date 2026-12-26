/**
 * The connection to the desktop app (ADR 0004). Core decides what follows from what the app says; this
 * only carries messages, and the keys in them are sealed.
 *
 * Chrome lets only the service worker start a native program, so the Port goes through it. Its end means
 * that the app is gone, whatever was the reason.
 */

import type {
	FromDesktopApp,
	RuntimeClient,
	SealedAccounts,
	SealedUnlockKey,
	ToDesktopApp,
	UnlockKeyRequest,
} from "@bittery/client-runtime/client";
import type { ThemePreference } from "../lib/theme";
import { NO_APP } from "./wake";

type Port = Pick<
	chrome.runtime.Port,
	"postMessage" | "disconnect" | "onMessage" | "onDisconnect"
>;
type Client = Pick<
	RuntimeClient,
	| "session"
	| "followDesktopApp"
	| "requestUnlockKey"
	| "unlockWithKey"
	| "requestAccounts"
	| "takeAccounts"
>;
type State = Extract<FromDesktopApp, { type: "state" }>;

export type FromAppWindow =
	/** Somebody locked the window. */
	| { type: "lock" }
	| { type: "use" }
	/** With the finger, or with the password in the app itself. */
	| { type: "unlock"; withBiometrics: boolean }
	/** At the first start: the app may hand its Accounts over. */
	| { type: "connect" };

export interface ToAppWindow {
	biometrics: State["biometrics"];
	/** The app has it open, and its key does not open it here. Then only the password does. */
	hasRefused: boolean;
	/** The app has an Account, and here is none yet. */
	canConnect: boolean;
	/** `asks` while the person has to answer in the app. */
	connecting: "asks" | "refused" | null;
}

/** After the app has ended, or was started anew. */
const AGAIN_AFTER_MS = 1_000;
/** Without the app on this computer Chrome says so at once, and somebody may ask all the time. */
const LOOK_EVERY_MS = 10_000;
const USE_EVERY_MS = 10_000;
/** The app answers at once, and Core asks its Server for the Travel policy. */
const SETTLES_IN_MS = 1_000;
/** Longer than a Server needs that does not answer. */
const PATIENCE_MS = 15_000;
/** The person has a minute, and then the app and the Server have to work. */
const CONNECTS_IN_MS = 90_000;

export interface AppLink {
	serveWindow(port: Port): void;
	/** After a click. `false` when the app cannot help, and somebody has to open the window. */
	unlock(withBiometrics?: boolean): Promise<boolean>;
	/** Somebody uses the Extension, so the app does not lock itself. */
	noteUse(): void;
	/** Looks for the app again, if it was not there. */
	look(): void;
	/** Set when a finger would open the app now. */
	biometrics(): State["biometrics"];
	/** Until then it may still open by itself, because the connection has just begun or is on its way back. */
	settled(): Promise<void>;
}

export function createAppLink(
	client: Client,
	{
		id,
		connect,
		showColors,
	}: {
		/** What the app verifies this Extension as. */
		id: string;
		connect: () => Promise<Port>;
		showColors: (colors: ThemePreference) => void;
	},
	{ againAfterMs = AGAIN_AFTER_MS, lookEveryMs = LOOK_EVERY_MS } = {},
): AppLink {
	let app: Port | undefined;
	let isConnecting = false;
	let state: State | undefined;
	let lookedAt = Number.NEGATIVE_INFINITY;
	let usedAt = Number.NEGATIVE_INFINITY;
	let hasRefused = false;
	let connecting: { requestId: string | null } | "refused" | null = null;
	let connectsUntil: ReturnType<typeof setTimeout> | undefined;
	let shown: ThemePreference | undefined;
	let settled = Promise.resolve();
	let settle = () => {};
	const windows = new Set<Port>();
	/** What the app was asked for, by the ids of the requests. */
	const waiting = new Map<string, (isOpen: boolean) => void>();

	/** From here on something may still open by itself, but nobody waits for long. */
	const begin = () => {
		settle();
		settled = new Promise((resolve) => {
			const timer = setTimeout(resolve, againAfterMs + SETTLES_IN_MS);
			settle = () => {
				clearTimeout(timer);
				resolve();
			};
		});
	};
	const say = (message: ToDesktopApp) => app?.postMessage(message);
	const biometrics = () => state?.biometrics ?? null;
	const tell = (window: Port) =>
		window.postMessage({
			biometrics: biometrics(),
			hasRefused,
			canConnect: known().length === 0 && (state?.accounts.length ?? 0) > 0,
			connecting: connecting && connecting !== "refused" ? "asks" : connecting,
		} satisfies ToAppWindow);
	const tellWindows = () => {
		for (const window of windows) tell(window);
	};
	const inApp = () =>
		client
			.session()
			.getSnapshot()
			.accounts.filter(({ inDesktopApp }) => inDesktopApp);
	/** Only somebody who has the same Account in both wants both to look the same. */
	const lookAlike = () => {
		if (!state || shown === state.colors || inApp().length === 0) return;
		shown = state.colors;
		showColors(shown);
	};

	/** Resolves to whether one of them is open then. */
	const ask = async (requests: readonly UnlockKeyRequest[]) => {
		const opened = requests.map(
			(request) =>
				new Promise<boolean>((resolve) => {
					const { requestId } = request;
					const answer = (isOpen: boolean) => {
						clearTimeout(timer);
						waiting.delete(requestId);
						resolve(isOpen);
					};
					const timer = setTimeout(() => answer(false), PATIENCE_MS);
					waiting.set(requestId, answer);
					say({ type: "requestUnlockKey", request });
				}),
		);
		const isOpen = (await Promise.all(opened)).includes(true);
		if (requests.length > 0 && app) {
			hasRefused = !isOpen;
			tellWindows();
		}
		return isOpen;
	};
	const follow = async (from: Port, next: State) => {
		state = next;
		// Once the app has locked, it starts anew.
		if (!next.accounts.some(({ isOpen }) => isOpen)) hasRefused = false;
		tellWindows();
		const requests = await client.followDesktopApp(id, next.accounts);
		if (app !== from) return;
		lookAlike();
		await ask(requests);
		if (app === from) settle();
	};
	const open = async (answer: SealedUnlockKey) => {
		const isOpen = await client.unlockWithKey(answer).then(
			() => true,
			() => false,
		);
		waiting.get(answer.requestId)?.(isOpen);
	};

	const settleConnecting = (next: typeof connecting) => {
		clearTimeout(connectsUntil);
		connecting = next;
		tellWindows();
	};
	/** After a click. The window closes when the app comes to the front, so this goes on without it. */
	const connectAccounts = async () => {
		if (!app || (connecting && connecting !== "refused")) return;
		const mine: { requestId: string | null } = { requestId: null };
		settleConnecting(mine);
		connectsUntil = setTimeout(
			() => connecting === mine && settleConnecting("refused"),
			CONNECTS_IN_MS,
		);
		try {
			const { userAgent } = navigator;
			const request = await client.requestAccounts({ asker: id, userAgent });
			mine.requestId = request.requestId;
			say({ type: "requestAccounts", request });
		} catch {
			settleConnecting("refused");
		}
	};
	const isAwaited = (requestId: string) =>
		connecting !== null &&
		connecting !== "refused" &&
		connecting.requestId === requestId;
	/** Core stores all of it or nothing. The app ends the Sessions again if it does not hear of that. */
	const takeAccounts = async (answer: SealedAccounts) => {
		const { requestId } = answer;
		if (!isAwaited(requestId)) return;
		try {
			await client.takeAccounts(answer);
			say({ type: "accountsTaken", requestId });
			settleConnecting(null);
		} catch {
			settleConnecting("refused");
		}
	};

	const look = () => {
		if (app || isConnecting || performance.now() - lookedAt < lookEveryMs)
			return;
		lookedAt = performance.now();
		begin();
		isConnecting = true;
		connect()
			.then(listen, settle)
			.finally(() => {
				isConnecting = false;
			});
	};
	const listen = (mine: Port) => {
		app = mine;
		mine.onMessage.addListener((message: FromDesktopApp | typeof NO_APP) => {
			if (app !== mine) return;
			if (message === NO_APP)
				return void client.followDesktopApp(id, []).catch(() => {});
			if (message.type === "state") followOrLeave(mine, message);
			if (message.type === "unlockKey") void open(message.answer);
			if (message.type === "accounts") void takeAccounts(message.answer);
			if (message.type === "accountsRefused" && isAwaited(message.requestId))
				settleConnecting("refused");
		});
		mine.onDisconnect.addListener(() => leave(mine, againAfterMs));
	};
	/** Whoever cannot follow must not go on with what was said before. */
	const followOrLeave = (mine: Port, next: State) =>
		void follow(mine, next).catch(() => {
			// Chrome tells only the other end about this.
			mine.disconnect();
			leave(mine, lookEveryMs);
		});
	/** The app is gone, whoever has ended it. Core hears it, and the own clock counts again. */
	const leave = (mine: Port, againAfter: number) => {
		if (app !== mine) return;
		const wasThere = state !== undefined;
		app = undefined;
		state = undefined;
		hasRefused = false;
		for (const answer of [...waiting.values()]) answer(false);
		settleConnecting(null);
		void client.followDesktopApp(id, null).catch(() => {});
		if (!wasThere) return settle();
		begin();
		// The next native host waits for the app by itself.
		setTimeout(() => {
			lookedAt = Number.NEGATIVE_INFINITY;
			look();
		}, againAfter);
	};
	/** Somebody signed in after the app had said this. It is about that Account as well. */
	const known = () =>
		client
			.session()
			.getSnapshot()
			.accounts.filter(({ access }) => access !== "signedOut")
			.map(({ accountId }) => accountId);
	let followedBy: readonly string[] = [];
	client.session().subscribe(() => {
		lookAlike();
		const accounts = known();
		if (accounts.length !== followedBy.length) tellWindows();
		const isNew = accounts.some((it) => !followedBy.includes(it));
		followedBy = accounts;
		if (isNew && app && state) followOrLeave(app, state);
	});

	const unlock = async (withBiometrics = biometrics() !== null) => {
		const locked = inApp().filter(({ access }) => access === "locked");
		const open = locked.filter((it) => it.inDesktopApp === "unlocked");
		if (open.length > 0) {
			const requests = open.map((it) =>
				client.requestUnlockKey(id, it.accountId).catch(() => []),
			);
			return ask((await Promise.all(requests)).flat());
		}
		if (locked.length === 0) return false;
		// Core asks for the keys as soon as it is open there.
		say({ type: "askToUnlock", withBiometrics });
		return true;
	};
	const noteUse = () => {
		if (performance.now() - usedAt < USE_EVERY_MS) return;
		usedAt = performance.now();
		say({ type: "noteUse" });
	};

	look();
	return {
		unlock,
		noteUse,
		look,
		biometrics,
		settled: () => settled,
		serveWindow(port) {
			// Unlike a website, the person has just opened it.
			lookedAt = Number.NEGATIVE_INFINITY;
			look();
			windows.add(port);
			port.onDisconnect.addListener(() => windows.delete(port));
			port.onMessage.addListener(async (message: FromAppWindow) => {
				if (message.type === "lock") say({ type: "lock" });
				if (message.type === "use") noteUse();
				if (message.type === "unlock") await unlock(message.withBiometrics);
				if (message.type === "connect") await connectAccounts();
			});
			// So the window does not begin with a lock that opens by itself.
			void settled.then(() => windows.has(port) && tell(port));
		},
	};
}

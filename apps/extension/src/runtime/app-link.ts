import type {
	BrowserAction,
	BrowserAnswer,
	BrowserPage,
	FromDesktopApp,
	ToDesktopApp,
} from "@bittery/client-runtime/protocol";

export type State = Extract<FromDesktopApp, { type: "state" }>;
type Port = Pick<
	chrome.runtime.Port,
	"onMessage" | "onDisconnect" | "postMessage" | "disconnect"
>;
type Request = { finish(answer: BrowserAnswer): void; epoch: string };
const refused = { type: "refused" } as const;
/** Desktop ends the connection for a longer message. `browsers/frames.rs` there has the same limit. */
const MOST_BYTES = 64 * 1024;

const isTooLong = (message: ToDesktopApp) =>
	new TextEncoder().encode(JSON.stringify(message)).length > MOST_BYTES;

/** The native Port is never exposed to an Extension page or a content script. */
export function createAppLink(
	open: () => Port,
	profile: {
		read(): Promise<string | null>;
		keep(token: string): Promise<void>;
	},
	changed: (contactOnly?: boolean) => void,
) {
	let port: Port | undefined;
	let state: State | undefined;
	let connecting: "asking" | "declined" | undefined;
	const pending = new Map<string, Request>();
	function clear(next?: State) {
		state = next;
		if (!next) connecting = undefined;
		for (const request of pending.values()) request.finish(refused);
		changed();
	}
	function send(message: ToDesktopApp) {
		port?.postMessage(message);
	}
	function start() {
		if (port) return;
		const mine = open();
		port = mine;
		const gone = () => {
			if (port !== mine) return;
			const reconnect = state?.approved;
			port = undefined;
			clear();
			// The installed host waits for Desktop. Retry once after a live connection,
			// never spin when native messaging is disabled or the app is uninstalled.
			if (reconnect) setTimeout(start, 500);
		};
		mine.onDisconnect.addListener(gone);
		mine.onMessage.addListener(async (message: FromDesktopApp) => {
			if (mine !== port) return;
			switch (message.type) {
				case "ready": {
					const token = await profile.read().catch(() => null);
					if (port === mine) send({ type: "hello", profile: token });
					break;
				}
				case "approved":
					connecting = undefined;
					try {
						await profile.keep(message.profile);
					} catch {
						mine.disconnect();
						gone();
					}
					break;
				case "declined":
					connecting = "declined";
					changed();
					break;
				case "state":
					if (state && state.epoch === message.epoch) {
						// Only the offline notice changes within an epoch. Preserve the
						// connection object to which pending fills and prompts belong.
						state.accounts = message.accounts;
						changed(true);
						break;
					}
					clear(message);
					break;
				case "answer": {
					const request = pending.get(message.id);
					if (request && message.epoch === request.epoch)
						request.finish(message.answer);
					break;
				}
			}
		});
	}
	return {
		start,
		retry() {
			if (state) return;
			// A port can still be waiting on a host that Chrome failed to launch.
			const previous = port;
			port = undefined;
			previous?.disconnect();
			start();
		},
		get state() {
			return state;
		},
		get connecting() {
			return connecting;
		},
		connect() {
			if (!state || connecting === "asking") return;
			connecting = "asking";
			send({ type: "connect" });
			changed();
		},
		show() {
			if (state?.approved) send({ type: "open" });
		},
		unlock() {
			if (state?.approved)
				send({ type: "askToUnlock", withBiometrics: state.biometrics });
		},
		lock() {
			if (!state?.approved) return;
			send({ type: "lock" });
			clear();
		},
		act(
			scope: State,
			page: BrowserPage,
			accountId: string,
			action: BrowserAction,
			signal: AbortSignal,
		) {
			return new Promise<BrowserAnswer>((resolve) => {
				if (
					signal.aborted ||
					state !== scope ||
					!scope.accounts.some((account) => account.accountId === accountId)
				)
					return resolve(refused);
				const id = crypto.randomUUID();
				const { epoch } = scope;
				// A website decides how long some of it is.
				const message = {
					type: "act",
					id,
					epoch,
					page,
					accountId,
					action,
				} as const;
				if (isTooLong(message)) return resolve(refused);
				const finish = (answer: BrowserAnswer) => {
					pending.delete(id);
					clearTimeout(timeout);
					signal.removeEventListener("abort", cancel);
					resolve(answer);
				};
				const cancel = () => {
					finish(refused);
					send({ type: "cancel", id });
				};
				const timeout = setTimeout(cancel, 65_000);
				signal.addEventListener("abort", cancel, { once: true });
				pending.set(id, { finish, epoch });
				send(message);
			});
		},
	};
}

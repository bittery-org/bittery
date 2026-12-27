import {
	createRuntimeClient,
	createWebActiveAccountStorage,
} from "@bittery/client-runtime/client";
import { serveCallers } from "./callers";
import { createClipboardDesk } from "./clipboard-desk";
import { createFillDesk } from "./fill-desk";
import { NEXT_STEP } from "./fill-messages";
import { createListDesk } from "./list-desk";
import { LIST_AGAIN } from "./list-messages";

import { createSaveDesk } from "./save-desk";
import { HAS_PASSWORD_FIELD, SHOW_QUESTION } from "./save-messages";
import { createServerDesk } from "./server-desk";
import { createShortcutDesk } from "./shortcut-desk";
import { createShownDesk } from "./shown-desk";
import {
	type AskTab,
	CLOSE_WINDOW,
	type OpenWindow,
	type ShowHint,
	type TabAnswer,
	type TakePicture,
} from "./wake";

const openWindow = async (tabId: number) =>
	(await chrome.runtime.sendMessage({
		type: "bittery:open-window",
		tabId,
	} satisfies OpenWindow)) === true;

const askTab = async (
	tabId: number,
	question: AskTab["question"],
): Promise<TabAnswer> =>
	(await chrome.runtime.sendMessage({
		type: "bittery:ask-tab",
		tabId,
		question,
	} satisfies AskTab)) || null;

import type { BrowserAnswer } from "@bittery/client-runtime/protocol";
import type { State } from "./app-link";
import { createPanel } from "./panel";
import type { PanelReply, PanelRequest } from "./panel-worker";
import { WINDOW_PORT } from "./window-port";

const activeAccount = createWebActiveAccountStorage(localStorage);
const worker = chrome.runtime.connect({ name: "desktop-ui" });
const callers = new Set<chrome.runtime.Port>();
const pending = new Map<string, (result: BrowserAnswer) => void>();
let accept: ((port: chrome.runtime.Port) => void) | undefined;
let end: (() => void) | undefined;
let current: ReturnType<typeof createPanel> | undefined;
function clear() {
	accept = undefined;
	current = undefined;
	end?.();
	end = undefined;
	for (const finish of pending.values()) finish({ type: "refused" });
	for (const port of callers) port.disconnect();
	callers.clear();
}
chrome.runtime.onConnect.addListener((port) => {
	if (!port.name.startsWith("bittery:")) return;
	if (!accept) return port.disconnect();
	callers.add(port);
	if (port.name.startsWith(`${WINDOW_PORT}:`)) {
		const panel = current;
		port.onDisconnect.addListener(() => panel?.clearSearch());
	}
	port.onDisconnect.addListener(() => callers.delete(port));
	accept(port);
});
worker.onDisconnect.addListener(() => {
	clear();
	window.close();
});
worker.onMessage.addListener((message: PanelReply) => {
	if (message.type === "answer")
		return pending.get(message.id)?.(message.answer);
	if (message.state && current?.refreshContact(message.state)) return;
	clear();
	if (message.state?.approved) start(message.state);
});

function start(state: State) {
	const { epoch } = state;
	const panel = createPanel(
		state,
		(accountId, action, where, signal) =>
			new Promise((resolve, reject) => {
				if (signal?.aborted) return reject();
				const id = crypto.randomUUID();
				const cancel = () => {
					pending.delete(id);
					worker.postMessage({ cancel: id });
					reject();
				};
				signal?.addEventListener("abort", cancel, { once: true });
				pending.set(id, (result) => {
					signal?.removeEventListener("abort", cancel);
					pending.delete(id);
					resolve(result);
				});
				worker.postMessage({
					id,
					epoch,
					accountId,
					action,
					...where,
				} satisfies PanelRequest);
			}),
		localStorage,
	);
	current = panel;
	const runtime = panel.transport;
	const client = createRuntimeClient({ transport: runtime });
	const stop = client.session().subscribe(() => {});
	const clipboard = createClipboardDesk(client);
	end = () => {
		clipboard.clear();
		void runtime.close();
		stop();
	};
	const fill = createFillDesk(client, (tabId) => askTab(tabId, NEXT_STEP));
	const save = createSaveDesk(client, {
		wasGenerated: panel.wasGenerated,
		look: async (tabId) => {
			const tab = await askTab(tabId, HAS_PASSWORD_FIELD);
			// While it loads nobody answers. Then nobody knows yet.
			return tab && { ...tab, hasPasswordField: tab.answer !== false };
		},
		show: (tabId) => askTab(tabId, SHOW_QUESTION),
		activeAccount: () => activeAccount.read(),
	});

	serveCallers(
		{
			addListener: (handler) => {
				accept = handler;
			},
		},
		{
			epoch,
			runtime,
			fill,
			save,
			shown: createShownDesk(client, fill.pointing),
			list: createListDesk(client, {
				allow: fill.allow,
				pointing: fill.pointing,
				openWindow,
				closeWindow: () => new BroadcastChannel(CLOSE_WINDOW).postMessage(null),
				listAgain: async (tabId) =>
					(await askTab(tabId, LIST_AGAIN))?.answer === true,
				questionFor: save.questionFor,
				prepare: async (where, kind) => {
					if (kind === "newPassword") return;
					const category =
						kind === "person"
							? "identity"
							: kind === "card"
								? "credit-card"
								: null;
					await Promise.all(
						state.accounts.map(({ accountId }) =>
							panel.browse(accountId, where, { category }),
						),
					);
				},
				takePicture: async (tabId, origin) =>
					(await chrome.runtime.sendMessage({
						type: "bittery:take-picture",
						tabId,
						origin,
					} satisfies TakePicture)) || null,
				hint: (tabId, isThere) =>
					void chrome.runtime.sendMessage({
						type: "bittery:show-hint",
						tabId,
						isThere,
					} satisfies ShowHint),
				activeAccount: () => activeAccount.read(),
			}),
			clipboard,
			servers: createServerDesk(client, {
				openWindow,
				tell: save.tell,
				activeAccount: () => activeAccount.read(),
			}),
			shortcuts: createShortcutDesk(client, {
				allow: fill.allow,
				tellPage: async (tabId, message) =>
					(await askTab(tabId, message))?.answer === true,
				openWindow,
			}),
		},
	);
}

/**
 * The one document that runs the Runtime. Everything opened lives here and in its Worker, so the
 * Extension is locked as soon as this document is gone.
 *
 * Its storage is `localStorage`, `sessionStorage` and IndexedDB, as on the Web. No content script can
 * read those, unlike `chrome.storage`. The Session is gone with the document, unless the desktop app has the
 * Account: then Core also keeps it sealed.
 */

import {
	createRuntimeClient,
	createWebActiveAccountStorage,
} from "@bittery/client-runtime/client";
import {
	createWebClientRuntime,
	encodeRuntimeClientIdentity,
} from "@bittery/client-runtime/web";
import { version } from "../../package.json";
import { chooseTheme } from "../lib/theme";
import { createAppLink } from "./app-link";
import { serveCallers } from "./callers";
import { createClipboardDesk } from "./clipboard-desk";
import { createFillDesk } from "./fill-desk";
import { NEXT_STEP } from "./fill-messages";
import { createListDesk } from "./list-desk";
import { LIST_AGAIN } from "./list-messages";
import { createPasskeyDesk } from "./passkey-desk";
import { createSaveDesk } from "./save-desk";
import { HAS_PASSWORD_FIELD, SHOW_QUESTION } from "./save-messages";
import { createServerDesk } from "./server-desk";
import { createShortcutDesk } from "./shortcut-desk";
import { createShownDesk } from "./shown-desk";
import {
	APP_PORT,
	type AskTab,
	CLOSE_WINDOW,
	type OpenApp,
	type OpenWindow,
	type ShowHint,
	type TabAnswer,
	type TakePicture,
} from "./wake";

const BROWSER_ID_KEY = "bittery_browser_id";

/** The Server shows this browser as one Device by this id. */
function browserId(): string {
	const id = localStorage.getItem(BROWSER_ID_KEY) ?? crypto.randomUUID();
	localStorage.setItem(BROWSER_ID_KEY, id);
	return id;
}

const { runtime, workerOwner } = createWebClientRuntime({
	// Vite only sees a Worker entry when this `new URL` stands inside `new Worker`.
	createWorker: () =>
		new Worker(new URL("./runtime.worker.ts", import.meta.url), {
			type: "module",
			name: encodeRuntimeClientIdentity({
				clientId: browserId(),
				platform: "extension",
				// Chrome gives this document no manifest.
				version,
			}),
		}),
});

// A lost Worker never comes back. Without this document the next caller starts a new one, locked.
workerOwner.channel("runtime").subscribe(
	() => {},
	() => window.close(),
);

const client = createRuntimeClient({ transport: runtime });
/** The one that the small window shows. */
const activeAccount = createWebActiveAccountStorage(localStorage);

window.addEventListener("online", () => {
	void client.networkReturned().catch(() => {});
});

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

/** The name is a secret of this document and the service worker, so whoever comes with it is that one. */
function connectApp(): Promise<chrome.runtime.Port> {
	const name = crypto.randomUUID();
	return new Promise((resolve, reject) => {
		const listen = (port: chrome.runtime.Port) => {
			if (port.name !== APP_PORT + name) return;
			chrome.runtime.onConnect.removeListener(listen);
			resolve(port);
		};
		chrome.runtime.onConnect.addListener(listen);
		const wish: OpenApp = { type: "bittery:open-app", name };
		chrome.runtime.sendMessage(wish).then(
			(isOpen) => {
				if (isOpen === true) return;
				chrome.runtime.onConnect.removeListener(listen);
				reject(new Error("The service worker did not answer."));
			},
			(error) => {
				chrome.runtime.onConnect.removeListener(listen);
				reject(error);
			},
		);
	});
}

// The session has to be known by the time somebody clicks.
client.session().subscribe(() => {});
const app = createAppLink(client, {
	id: chrome.runtime.id,
	connect: connectApp,
	showColors: chooseTheme,
});
const fill = createFillDesk(client, (tabId) => askTab(tabId, NEXT_STEP));
const save = createSaveDesk(client, {
	look: async (tabId) => {
		const tab = await askTab(tabId, HAS_PASSWORD_FIELD);
		// While it loads nobody answers. Then nobody knows yet.
		return tab && { ...tab, hasPasswordField: tab.answer !== false };
	},
	show: (tabId) => askTab(tabId, SHOW_QUESTION),
	activeAccount: () => activeAccount.read(),
});

// This has to happen before the first wait: the service worker calls a loaded document ready.
serveCallers(chrome.runtime.onConnect, {
	runtime,
	passkeys: createPasskeyDesk(
		{
			...client,
			recordActivity: (accountId) => {
				app.noteUse();
				return client.recordActivity(accountId);
			},
		},
		openWindow,
	),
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
		app,
	}),
	clipboard: createClipboardDesk(client),
	app,
	servers: createServerDesk(client, {
		openWindow,
		tell: save.tell,
		noteUse: app.noteUse,
		activeAccount: () => activeAccount.read(),
	}),
	shortcuts: createShortcutDesk(client, {
		allow: fill.allow,
		tellPage: async (tabId, message) =>
			(await askTab(tabId, message))?.answer === true,
		openWindow,
		app,
	}),
});

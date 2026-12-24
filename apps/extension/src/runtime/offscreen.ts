/**
 * The one document that runs the Runtime. Everything opened lives here and in its Worker, so the
 * Extension is locked as soon as this document is gone.
 *
 * Its storage is `localStorage`, `sessionStorage` and IndexedDB, as on the Web. No content script can
 * read those, unlike `chrome.storage`. The Session at the Server ends with the document.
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
import { createListDesk } from "./list-desk";
import { createPasskeyDesk } from "./passkey-desk";
import { createSaveDesk } from "./save-desk";
import { HAS_PASSWORD_FIELD, SHOW_QUESTION } from "./save-messages";
import { APP_PORT, type AskTab, type OpenWindow, type TabAnswer } from "./wake";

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

// The session has to be known by the time somebody clicks.
client.session().subscribe(() => {});
const app = createAppLink(client, {
	id: chrome.runtime.id,
	connect: () => chrome.runtime.connect({ name: APP_PORT }),
	showColors: chooseTheme,
});
const fill = createFillDesk(client);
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
	list: createListDesk(client, {
		allow: fill.allow,
		openWindow,
		questionFor: save.questionFor,
		app,
	}),
	clipboard: createClipboardDesk(),
	app,
});

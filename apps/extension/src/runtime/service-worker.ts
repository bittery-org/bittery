/**
 * Opens the document that runs the Runtime when somebody needs it. Callers then talk to the document
 * themselves, so nothing they say passes here, and a restart of this worker interrupts none of them. Only
 * the desktop app is reached through here, and what it has opened closes then until it is back.
 */

import { answerServers } from "./ask-server";
import { listenToShortcuts } from "./shortcuts";
import {
	APP_PORT,
	type AskTab,
	NO_APP,
	OFFSCREEN_PAGE,
	type OpenApp,
	type OpenWindow,
	type ShowHint,
	type TabAnswer,
	type TakePicture,
	WAKE,
} from "./wake";

const APP = "com.bittery.desktop";

let opening: Promise<void> | undefined;

async function isOpen(): Promise<boolean> {
	const documents = await chrome.runtime.getContexts({
		contextTypes: [chrome.runtime.ContextType.OFFSCREEN_DOCUMENT],
	});
	return documents.length > 0;
}

async function open(): Promise<void> {
	if (await isOpen()) return;
	try {
		await chrome.offscreen.createDocument({
			url: OFFSCREEN_PAGE,
			reasons: [
				chrome.offscreen.Reason.WORKERS,
				chrome.offscreen.Reason.CLIPBOARD,
			],
			justification:
				"Keeps the unlocked Vaults and their keys in one Worker, and clears a copied password.",
		});
	} catch (error) {
		// The service worker before this one may have opened it. Chrome allows only one.
		if (!(await isOpen())) throw error;
	}
}

const wake = () => {
	opening ??= open().finally(() => {
		opening = undefined;
	});
	return opening;
};

/** The small window at the sign of Bittery. A website can neither cover nor move it. */
async function openWindow({ tabId }: OpenWindow): Promise<void> {
	const { active, windowId } = await chrome.tabs.get(tabId);
	if (!active) throw new Error("Nobody looks at this tab.");
	await chrome.action.openPopup({ windowId });
}

async function takePicture({ tabId, origin }: TakePicture): Promise<string> {
	const look = async () => {
		const { active, windowId, url } = await chrome.tabs.get(tabId);
		if (!active || !url || new URL(url).origin !== origin)
			throw new Error("Nobody looks at this page.");
		return windowId;
	};
	const windowId = await look();
	const picture = await chrome.tabs.captureVisibleTab(windowId, {
		format: "png",
	});
	// Somebody may have gone to another tab meanwhile.
	await look();
	return picture;
}

const showHint = ({ tabId, isThere }: ShowHint) =>
	chrome.action.setBadgeText({ tabId, text: isThere ? "!" : "" });

async function askTab({ tabId, question }: AskTab): Promise<TabAnswer> {
	const { url: address } = await chrome.tabs.get(tabId);
	if (!address) return null;
	const answer = await chrome.tabs
		.sendMessage(tabId, question, { frameId: 0 })
		.catch(() => null);
	return { address, answer };
}

/** Passes on what the desktop app and the document of the Runtime say. Keys in it are sealed. */
async function openApp({ name }: OpenApp): Promise<void> {
	const port = chrome.runtime.connect({ name: APP_PORT + name });
	const app = chrome.runtime.connectNative(APP);
	app.onMessage.addListener((message) => port.postMessage(message));
	port.onMessage.addListener((message) => app.postMessage(message));
	port.onDisconnect.addListener(() => app.disconnect());
	app.onDisconnect.addListener(() => {
		// The app takes its entry out of the browser when somebody disconnects it. Otherwise the entry stays.
		const reason = chrome.runtime.lastError?.message ?? "";
		if (reason.includes("host not found")) port.postMessage(NO_APP);
		port.disconnect();
	});
}

function workFor(
	message: unknown,
	sender: chrome.runtime.MessageSender,
): Promise<unknown> | undefined {
	if (message === WAKE) return wake();
	const { type } = Object(message) as Partial<
		OpenWindow | AskTab | OpenApp | TakePicture | ShowHint
	>;
	const isFromRuntime = sender.url === chrome.runtime.getURL(OFFSCREEN_PAGE);
	if (type === "bittery:open-window" && isFromRuntime)
		return openWindow(message as OpenWindow);
	if (type === "bittery:open-app" && isFromRuntime)
		return openApp(message as OpenApp);
	if (type === "bittery:take-picture" && isFromRuntime)
		return takePicture(message as TakePicture);
	if (type === "bittery:show-hint" && isFromRuntime)
		return showHint(message as ShowHint);
	if (type === "bittery:ask-tab" && isFromRuntime)
		return askTab(message as AskTab);
}

chrome.runtime.onMessage.addListener((message, sender, answer) => {
	const work = workFor(message, sender);
	work?.then(
		(result) => answer(result === undefined ? true : result),
		() => answer(false),
	);
	return work !== undefined;
});

answerServers(wake);
listenToShortcuts(wake);

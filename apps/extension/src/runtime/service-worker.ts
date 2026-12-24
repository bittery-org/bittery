/**
 * Opens the document that runs the Runtime when somebody needs it. Callers then talk to the document
 * themselves, so nothing they say passes here, and a restart of this worker interrupts nobody.
 */

import {
	type AskTab,
	OFFSCREEN_PAGE,
	type OpenWindow,
	type TabAnswer,
	WAKE,
} from "./wake";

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

/** The small window at the sign of Bittery. A website can neither cover nor move it. */
async function openWindow({ tabId }: OpenWindow): Promise<void> {
	const { active, windowId } = await chrome.tabs.get(tabId);
	if (!active) throw new Error("Nobody looks at this tab.");
	await chrome.action.openPopup({ windowId });
}

async function askTab({ tabId, question }: AskTab): Promise<TabAnswer> {
	const { url: address } = await chrome.tabs.get(tabId);
	if (!address) return null;
	const answer = await chrome.tabs
		.sendMessage(tabId, question, { frameId: 0 })
		.catch(() => null);
	return { address, answer };
}

function workFor(
	message: unknown,
	sender: chrome.runtime.MessageSender,
): Promise<unknown> | undefined {
	if (message === WAKE) {
		opening ??= open().finally(() => {
			opening = undefined;
		});
		return opening;
	}
	const { type } = Object(message) as Partial<OpenWindow | AskTab>;
	const isFromRuntime = sender.url === chrome.runtime.getURL(OFFSCREEN_PAGE);
	if (type === "bittery:open-window" && isFromRuntime)
		return openWindow(message as OpenWindow);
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

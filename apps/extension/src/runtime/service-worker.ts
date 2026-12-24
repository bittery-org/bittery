/**
 * Opens the document that runs the Runtime when somebody needs it. Callers then talk to the document
 * themselves, so nothing they say passes here, and a restart of this worker interrupts nobody.
 */

import { OFFSCREEN_PAGE, WAKE } from "./wake";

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
			reasons: [chrome.offscreen.Reason.WORKERS],
			justification: "Keeps the unlocked Vaults and their keys in one Worker.",
		});
	} catch (error) {
		// The service worker before this one may have opened it. Chrome allows only one.
		if (!(await isOpen())) throw error;
	}
}

chrome.runtime.onMessage.addListener((message, _sender, answer) => {
	if (message !== WAKE) return;
	opening ??= open().finally(() => {
		opening = undefined;
	});
	opening.then(
		() => answer(true),
		() => answer(false),
	);
	return true;
});

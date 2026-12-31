import type { BrowserPage } from "@bittery/client-runtime/protocol";

export interface Target {
	page: BrowserPage;
	url: string;
}

/** A same-origin navigation, including a history change, also ends a choice. */
export async function activePage(): Promise<Target | undefined> {
	const [tab] = await chrome.tabs.query({
		active: true,
		lastFocusedWindow: true,
	});
	const tabId = tab?.id;
	if (!tab || tabId === undefined || tab.pendingUrl) return;
	const frame = await chrome.webNavigation.getFrame({ tabId, frameId: 0 });
	if (
		!frame?.documentId ||
		frame.documentLifecycle !== "active" ||
		frame.url !== tab.url
	)
		return;
	const { url, documentId } = frame;
	const origin = URL.parse(url)?.origin;
	if (!origin || !/^https?:\/\//.test(origin)) return;
	return { page: { tabId, frameId: 0, documentId, origin }, url };
}

export function samePage(one: Target, two?: Target) {
	return (
		!!two &&
		one.url === two.url &&
		one.page.tabId === two.page.tabId &&
		one.page.frameId === two.page.frameId &&
		one.page.origin === two.page.origin &&
		one.page.documentId === two.page.documentId
	);
}

export function isPopup(
	sender: chrome.runtime.MessageSender | undefined,
	url: string,
) {
	return (
		sender?.url === url &&
		sender.origin === url.slice(0, url.lastIndexOf("/")) &&
		!sender.tab &&
		(sender.frameId ?? 0) === 0
	);
}

/**
 * `sender.url` stays the address that the document was loaded with. A page can go on without loading, so
 * only the tab says where it is now.
 */
export function website(
	sender?: chrome.runtime.MessageSender,
): Target | undefined {
	const { id: tabId, url } = sender?.tab ?? {};
	const { origin, documentId, frameId } = sender ?? {};
	if (
		!sender?.tab?.active ||
		tabId === undefined ||
		!url ||
		!documentId ||
		frameId !== 0 ||
		!origin ||
		!/^https?:\/\//.test(origin) ||
		URL.parse(url)?.origin !== origin ||
		sender.documentLifecycle !== "active"
	)
		return;
	return { page: { tabId, frameId, documentId, origin }, url };
}

export interface Website {
	origin: string;
	tabId: number;
	documentId?: string;
	url?: string;
}

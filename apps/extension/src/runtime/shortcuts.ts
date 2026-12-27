/** The keys and the menu of the right mouse button, in the service worker. */

import {
	type FromKeys,
	SHORTCUT_PORT,
	type Shortcut,
} from "./shortcut-messages";

const COMMAND = "fill-in";
/** Always the same words: the browser does not say that the menu opens, so it cannot name a login. */
const MENU: Record<Shortcut, string> = {
	login: "menuLogin",
	userName: "menuUserName",
	password: "menuPassword",
	oneTimeCode: "menuCode",
	newPassword: "menuNewPassword",
};

export function listenToShortcuts(
	wake: () => Promise<void>,
	connection: () => string | undefined,
): void {
	const say = async (shortcut: Shortcut, tab: chrome.tabs.Tab | undefined) => {
		const { id: tabId, url: address } = tab ?? {};
		if (!tab?.active || tabId === undefined || !/^https?:/.test(address ?? ""))
			return;
		// A choice made while disconnected cannot carry over to the next unlock.
		const epoch = connection();
		if (!epoch) return chrome.action.openPopup({ windowId: tab.windowId });
		const frame = await chrome.webNavigation.getFrame({ tabId, frameId: 0 });
		if (!frame?.documentId || frame.url !== address) return;
		await wake();
		if (connection() !== epoch) return;
		const port = chrome.runtime.connect({ name: `${SHORTCUT_PORT}:${epoch}` });
		port.postMessage({
			shortcut,
			documentId: frame.documentId,
			tabId,
			address: address ?? "",
		} satisfies FromKeys);
	};
	chrome.commands.onCommand.addListener((command, tab) => {
		if (command === COMMAND) void say("login", tab).catch(() => {});
	});
	chrome.runtime.onInstalled.addListener(() => {
		chrome.contextMenus.removeAll(() => {
			for (const [id, name] of Object.entries(MENU))
				chrome.contextMenus.create({
					id,
					title: chrome.i18n.getMessage(name),
					contexts: ["editable"],
					documentUrlPatterns: ["http://*/*", "https://*/*"],
				});
		});
	});
	chrome.contextMenus.onClicked.addListener(({ menuItemId, frameId }, tab) => {
		// What a page embeds gets nothing, as everywhere.
		if (frameId !== 0 || !Object.hasOwn(MENU, menuItemId)) return;
		void say(menuItemId as Shortcut, tab).catch(() => {});
	});
}

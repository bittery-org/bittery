import { type Website, website } from "./page";
/**
 * Who may ask the Runtime, and what. This is the only place that decides it.
 *
 * Only what the browser says about the sender counts. A name or a message proves nothing, because a
 * website can take over the process that its content script runs in.
 */

import type { RuntimeTransport } from "@bittery/client-runtime/client";
import type { createClipboardDesk } from "./clipboard-desk";
import type { FillDesk } from "./fill-desk";
import type { ListDesk } from "./list-desk";
import type { SaveDesk } from "./save-desk";
import type { ServerDesk } from "./server-desk";
import { SERVER_PORT, SERVER_WINDOW_PORT } from "./server-messages";
import type { ShortcutDesk } from "./shortcut-desk";
import { SHORTCUT_PORT } from "./shortcut-messages";
import type { ShownDesk } from "./shown-desk";
import {
	CLIPBOARD_PORT,
	FILL_PORT,
	FILL_WINDOW_PORT,
	LIST_FRAME_PORT,
	LIST_PAGE,
	LIST_PORT,
	SAVE_PORT,
	SHOWN_PORT,
} from "./wake";
import { serveWindow, WINDOW_PORT } from "./window-port";

export type Caller =
	/** The small window. A person uses Bittery itself there. */
	| { kind: "window" }
	/** The list, in a frame on a website. Anybody can put it there, so it proves nothing yet. */
	| { kind: "list"; tabId: number }
	/** The service worker, which passes on what the browser asks. */
	| { kind: "browser" }
	/** A website, or the content script that runs in it. */
	| {
			kind: "website";
			origin: string;
			tabId: number;
			documentId?: string;
			url?: string;
	  };

const WINDOW_PAGE = "/popup.html";
const SERVICE_WORKER = "/service-worker-loader.js";

export function whoAsks(
	sender: chrome.runtime.MessageSender | undefined,
	extensionOrigin = location.origin,
): Caller | undefined {
	// The browser names no origin for it.
	if (
		sender?.url === `${extensionOrigin}${SERVICE_WORKER}` &&
		sender.tab === undefined
	)
		return { kind: "browser" };
	if (sender?.url === undefined || sender.origin === undefined) return;
	const { origin, url, tab } = sender;
	// What is embedded asks for nobody, also a page of the Extension: a website can show, cover and move it.
	if ((sender.frameId ?? 0) !== 0) {
		const isList =
			origin === extensionOrigin && new URL(url).pathname === `/${LIST_PAGE}`;
		return isList && tab?.id !== undefined
			? { kind: "list", tabId: tab.id }
			: undefined;
	}
	if (origin === extensionOrigin)
		return !tab && url === extensionOrigin + WINDOW_PAGE
			? { kind: "window" }
			: undefined;
	const target = website(sender);
	if (target)
		return {
			kind: "website",
			origin,
			tabId: target.page.tabId,
			documentId: target.page.documentId,
			url: target.url,
		};
}

interface Desks {
	epoch: string;
	runtime: RuntimeTransport;
	fill: FillDesk;
	list: ListDesk;
	save: SaveDesk;
	shown: ShownDesk;
	clipboard: ReturnType<typeof createClipboardDesk>;
	servers: ServerDesk;
	shortcuts: ShortcutDesk;
}

export function serveCallers(
	onConnect: {
		addListener(handler: (port: chrome.runtime.Port) => void): void;
	},
	{
		epoch,
		runtime,
		fill,
		list,
		save,
		shown,
		clipboard,
		servers,
		shortcuts,
	}: Desks,
): void {
	const forWindow: Record<string, (port: chrome.runtime.Port) => void> = {
		[`${WINDOW_PORT}:${epoch}`]: (port) => serveWindow(port, runtime),
		[FILL_WINDOW_PORT]: fill.serveWindow,
		[CLIPBOARD_PORT]: clipboard.serveWindow,
		[SERVER_WINDOW_PORT]: servers.serveWindow,
	};
	/** All that a website may ask. */
	const forWebsite: Record<
		string,
		(port: chrome.runtime.Port, website: Website) => void
	> = {
		[FILL_PORT]: fill.serveWebsite,
		[LIST_PORT]: list.serveWebsite,
		[SAVE_PORT]: save.serveWebsite,
		[SHOWN_PORT]: shown.serveWebsite,
	};
	onConnect.addListener((port) => {
		const { name } = port;
		// Other parts of the Extension have Ports of their own.
		if (
			name !== LIST_FRAME_PORT &&
			name !== SERVER_PORT &&
			!name.startsWith(`${SHORTCUT_PORT}:`) &&
			!Object.hasOwn({ ...forWindow, ...forWebsite }, name)
		)
			return;
		const caller = whoAsks(port.sender);
		if (caller?.kind === "list" && name === LIST_FRAME_PORT)
			list.serveFrame(port, caller.tabId);
		else if (caller?.kind === "browser" && name === SERVER_PORT)
			servers.serveBrowser(port);
		else if (caller?.kind === "browser" && name === `${SHORTCUT_PORT}:${epoch}`)
			shortcuts.serveBrowser(port);
		else if (caller?.kind === "window" && Object.hasOwn(forWindow, name))
			forWindow[name]?.(port);
		else if (caller?.kind === "website" && Object.hasOwn(forWebsite, name))
			forWebsite[name]?.(port, caller);
		else port.disconnect();
	});
}

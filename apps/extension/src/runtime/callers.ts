/**
 * Who may ask the Runtime, and what. This is the only place that decides it.
 *
 * Only what the browser says about the sender counts. A name or a message proves nothing, because a
 * website can take over the process that its content script runs in.
 */

import type { RuntimeTransport } from "@bittery/client-runtime/client";
import { serveWindow, WINDOW_PORT } from "./window-port";

export type Caller =
	/** The small window. A person uses Bittery itself there. */
	| { kind: "window" }
	/** A website, or the content script that runs in it. */
	| { kind: "page"; tabId: number; frameId: number; documentId: string }
	/** A page of the Extension inside a website, which can show, cover or move it. */
	| { kind: "card"; tabId: number; frameId: number; documentId: string };

const WINDOW_PAGE = "/popup.html";

export function whoAsks(
	sender: chrome.runtime.MessageSender | undefined,
	extensionOrigin = location.origin,
): Caller | undefined {
	if (sender?.url === undefined || sender.origin === undefined) return;
	const isOwnPage = sender.origin === extensionOrigin;
	const isTopLevel = (sender.frameId ?? 0) === 0;
	if (isOwnPage && isTopLevel)
		return new URL(sender.url).pathname === WINDOW_PAGE
			? { kind: "window" }
			: undefined;
	const tabId = sender.tab?.id;
	const { frameId, documentId } = sender;
	if (tabId === undefined || frameId === undefined || documentId === undefined)
		return;
	return { kind: isOwnPage ? "card" : "page", tabId, frameId, documentId };
}

export function serveCallers(
	onConnect: Pick<typeof chrome.runtime.onConnect, "addListener">,
	runtime: RuntimeTransport,
): void {
	onConnect.addListener((port) => {
		// Other parts of the Extension have Ports of their own.
		if (port.name !== WINDOW_PORT) return;
		if (whoAsks(port.sender)?.kind === "window") serveWindow(port, runtime);
		else port.disconnect();
	});
}

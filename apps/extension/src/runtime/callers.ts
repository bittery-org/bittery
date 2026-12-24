/**
 * Who may ask the Runtime, and what. This is the only place that decides it.
 *
 * Only what the browser says about the sender counts. A name or a message proves nothing, because a
 * website can take over the process that its content script runs in.
 */

import type { RuntimeTransport } from "@bittery/client-runtime/client";
import type { PasskeyDesk } from "./passkey-desk";
import { PASSKEY_WINDOW_PORT } from "./passkey-messages";
import { PASSKEY_PORT } from "./wake";
import { serveWindow, WINDOW_PORT } from "./window-port";

export type Caller =
	/** The small window. A person uses Bittery itself there. */
	| { kind: "window" }
	/** A website, or the content script that runs in it. */
	| { kind: "website"; origin: string; tabId: number };

const WINDOW_PAGE = "/popup.html";

export function whoAsks(
	sender: chrome.runtime.MessageSender | undefined,
	extensionOrigin = location.origin,
): Caller | undefined {
	if (sender?.url === undefined || sender.origin === undefined) return;
	// What is embedded asks for nobody, also a page of the Extension: a website can show, cover and move it.
	if ((sender.frameId ?? 0) !== 0) return;
	const { origin, url, tab } = sender;
	if (origin === extensionOrigin)
		return new URL(url).pathname === WINDOW_PAGE
			? { kind: "window" }
			: undefined;
	return tab?.id === undefined
		? undefined
		: { kind: "website", origin, tabId: tab.id };
}

export function serveCallers(
	onConnect: Pick<typeof chrome.runtime.onConnect, "addListener">,
	runtime: RuntimeTransport,
	passkeys: PasskeyDesk,
): void {
	onConnect.addListener((port) => {
		const { name } = port;
		// Other parts of the Extension have Ports of their own.
		if (![WINDOW_PORT, PASSKEY_WINDOW_PORT, PASSKEY_PORT].includes(name))
			return;
		const caller = whoAsks(port.sender);
		if (caller?.kind === "window" && name === WINDOW_PORT)
			return serveWindow(port, runtime);
		if (caller?.kind === "window" && name === PASSKEY_WINDOW_PORT)
			return passkeys.serveWindow(port);
		// The one thing that a website may ask.
		if (caller?.kind === "website" && name === PASSKEY_PORT)
			return passkeys.serveWebsite(port, caller);
		port.disconnect();
	});
}

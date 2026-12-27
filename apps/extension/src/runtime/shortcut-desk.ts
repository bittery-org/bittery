/**
 * The keys and the right mouse button. Both come from the browser, so a person wants it. It fills in at
 * once only what the list would offer without a word of warning. Everything else is said first.
 */

import type { RuntimeClient } from "@bittery/client-runtime/client";
import type { ItemEditGuard } from "@bittery/client-runtime/protocol";
import { hasEncryption } from "../lib/address";
import { targetsFor, withCodes } from "./code-desk";
import type { FillWish } from "./fill-messages";
import {
	AT_FIELD,
	type AtField,
	type FromKeys,
	type Shortcut,
} from "./shortcut-messages";

type Port = Pick<chrome.runtime.Port, "onMessage" | "disconnect">;

export interface ShortcutDesk {
	serveBrowser(port: Port): void;
}

export function createShortcutDesk(
	client: Pick<
		RuntimeClient,
		"session" | "findLogins" | "items" | "readTotpLink" | "setLoginCode"
	>,
	{
		allow,
		tellPage,
		openWindow,
	}: {
		allow: (wish: FillWish) => void;
		/** Whether the page has a field for it. */
		tellPage: (tabId: number, message: AtField) => Promise<boolean>;
		openWindow: (tabId: number) => Promise<boolean>;
	},
): ShortcutDesk {
	const isLocked = () =>
		!client
			.session()
			.getSnapshot()
			.accounts.some(({ access }) => access === "unlocked");

	const act = async ({ shortcut, tabId, address, documentId }: FromKeys) => {
		const { origin } = new URL(address);
		const show = (how: AtField["how"]) =>
			tellPage(tabId, { type: AT_FIELD, shortcut, how });
		const isMade = shortcut === "newPassword";
		if (isLocked() || isMade) {
			// Without encryption the list makes none. The window does, and somebody copies it.
			const isListed = !isMade || hasEncryption(origin);
			if (!isListed || !(await show("list"))) await openWindow(tabId);
			return;
		}
		const { logins: all } = await client.findLogins(origin);
		const wantsCode = shortcut === "oneTimeCode";
		const logins = wantsCode ? await withCodes(client, all) : all;
		// The list sets them up, where that is possible.
		const canSetUp = wantsCode && (await targetsFor(client, all)).length > 0;
		const login = meant(shortcut, logins);
		const isClear = login?.isExact && !login.losesEncryption;
		if (isClear && hasEncryption(origin)) {
			const { accountId, itemId } = login;
			const only = shortcut === "login" ? undefined : [shortcut];
			allow({
				tabId,
				origin,
				accountId,
				itemId,
				isForeign: false,
				...("guard" in login && { guard: login.guard as ItemEditGuard }),
				only,
				...(documentId && { documentId, url: address }),
			});
			if (await show("fill")) return;
		} else if (logins.length > 0 || canSetUp) {
			if (await show("list")) return;
		}
		// There is no field, or no login for this page. The window says so, and has every other login.
		await openWindow(tabId);
	};

	return {
		serveBrowser(port) {
			port.onMessage.addListener((message: FromKeys) => {
				port.disconnect();
				void act(message).catch(() => {});
			});
		},
	};
}

/** The keys take the one that was used last. For a single value somebody says whose it is. */
function meant<Login>(
	shortcut: Shortcut,
	logins: readonly Login[],
): Login | undefined {
	return shortcut === "login" || logins.length === 1 ? logins[0] : undefined;
}

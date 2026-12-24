/**
 * Brings a Login from the small window into a page. The window only names it. The page gets the values
 * over its own Port, and Core looks at the address that the browser gives that Port.
 */

import type { PageValue, RuntimeClient } from "@bittery/client-runtime/client";
import type { FillWish, FromFillPage, ToFillWindow } from "./fill-messages";
import type { Website } from "./passkey-desk";

type Port = Pick<
	chrome.runtime.Port,
	"postMessage" | "disconnect" | "onMessage" | "onDisconnect"
>;

/** So that a message of a page cannot name anything else. */
const VALUES = Object.keys({
	userName: true,
	password: true,
	oneTimeCode: true,
	cardNumber: true,
	cardName: true,
	cardExpiry: true,
	cardCvv: true,
	name: true,
	firstName: true,
	lastName: true,
	email: true,
	phone: true,
	street: true,
	city: true,
	state: true,
	postalCode: true,
	country: true,
	dateOfBirth: true,
} satisfies Record<PageValue, true>) as PageValue[];
/** The page answers at once, or it never will. */
const PAGE_ANSWERS_MS = 3_000;

export interface FillDesk {
	serveWindow(port: Port): void;
	serveWebsite(port: Port, website: Website): void;
	/** For a choice that was not made in the window. */
	allow(wish: FillWish): void;
}

export function createFillDesk(
	client: Pick<RuntimeClient, "fillIn">,
	pageAnswersMs = PAGE_ANSWERS_MS,
): FillDesk {
	interface Open extends FillWish {
		tell(outcome: ToFillWindow): void;
	}
	let open: Open | undefined;

	return {
		allow(wish) {
			const mine: Open = { ...wish, tell: () => forget() };
			const forget = () => {
				if (open === mine) open = undefined;
			};
			setTimeout(forget, pageAnswersMs);
			open = mine;
		},
		serveWindow(port) {
			let mine: Open | undefined;
			const forget = () => {
				if (open === mine) open = undefined;
			};
			port.onMessage.addListener((wish: FillWish) => {
				const tell = (outcome: ToFillWindow) => {
					clearTimeout(timer);
					forget();
					port.postMessage(outcome);
				};
				const timer = setTimeout(() => tell("nothing"), pageAnswersMs);
				mine = { ...wish, tell };
				open = mine;
				port.postMessage("ready" satisfies ToFillWindow);
			});
			port.onDisconnect.addListener(forget);
		},
		serveWebsite(port, { origin, tabId }) {
			const wish = open;
			// Nobody chose anything for this page.
			if (wish?.tabId !== tabId) return port.disconnect();
			// One choice fills in one page once.
			open = undefined;
			if (wish.origin !== origin) {
				port.disconnect();
				return wish.tell("nothing");
			}
			port.onDisconnect.addListener(() => wish.tell("nothing"));
			port.onMessage.addListener(async (message: FromFillPage) => {
				if (Object(message).type === "done") return wish.tell("filled");
				const asked: unknown = Object(message).values;
				const wanted = VALUES.filter(
					(value) => Array.isArray(asked) && asked.includes(value),
				);
				try {
					if (wanted.length === 0) throw new Error("There is no field.");
					const { accountId, itemId, isForeign } = wish;
					const address = origin;
					port.postMessage(
						await client.fillIn({
							accountId,
							itemId,
							isForeign,
							address,
							wanted,
						}),
					);
				} catch {
					port.disconnect();
					wish.tell("nothing");
				}
			});
		},
	};
}

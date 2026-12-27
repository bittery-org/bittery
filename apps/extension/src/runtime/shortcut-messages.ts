/** What somebody asks for with the keys or with the right mouse button. */

import type { WantedValue } from "./fill-messages";

export const SHORTCUT_PORT = "bittery:shortcut";

/** `login` is everything that a sign-in needs, and the others go into one field. */
export type Shortcut =
	| "login"
	| Extract<
			WantedValue,
			"userName" | "password" | "oneTimeCode" | "newPassword"
	  >;

/** What a login has for a single field. */
export type OnlyValue = Exclude<Shortcut, "login" | "newPassword">;

/** From the service worker. The browser names the page, and no website can send this. */
export interface FromKeys {
	documentId?: string;
	shortcut: Shortcut;
	tabId: number;
	address: string;
}

export const AT_FIELD = "bittery:at-field";

/** To the page. It answers whether there is a field for it. */
export interface AtField {
	type: typeof AT_FIELD;
	shortcut: Shortcut;
	/** `list` when somebody still has to choose or to read something. */
	how: "fill" | "list";
}

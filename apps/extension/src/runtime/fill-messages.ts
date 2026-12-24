import type { LoginValue, LoginValues } from "@bittery/client-runtime/client";

/** From the small window to the page. Neither says which Login, so a page learns nothing from it. */
export const LOOK_FOR_FIELDS = "bittery:look-for-fields";
export const FILL_IN = "bittery:fill-in";

/** What somebody chose in the small window. */
export interface FillWish {
	tabId: number;
	/** Of the page that the window showed them. The tab may have gone on since. */
	origin: string;
	accountId: string;
	itemId: string;
	/** They saw that the Login belongs to another address. */
	isForeign: boolean;
}

/** `ready` once the document waits for the page, then how it went. */
export type ToFillWindow = "ready" | "filled" | "nothing";

export type FromFillPage =
	{ type: "wanted"; values: LoginValue[] } | { type: "done" };

export type ToFillPage = LoginValues;

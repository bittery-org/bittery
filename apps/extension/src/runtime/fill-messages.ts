import type { FilledValue, PageValue } from "@bittery/client-runtime/client";

/** From the small window to the page. Neither says which Item, so a page learns nothing from it. */
export const LOOK_FOR_FIELDS = "bittery:look-for-fields";
export const FILL_IN = "bittery:fill-in";
/** Somebody has chosen a Login in this tab. If the page has an empty field for more of it, it asks. */
export const NEXT_STEP = "bittery:next-step";

/** What a page has fields for. It answers with all of them. */
export type FillKind = "login" | "card" | "person";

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
	| { type: "wanted"; values: PageValue[] }
	/** After `NEXT_STEP`. `userName` is the one that the page shows. */
	| { type: "next"; values: PageValue[]; userName: string | null }
	| { type: "done" };

export type ToFillPage = FilledValue[];

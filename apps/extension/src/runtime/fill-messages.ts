import type { PageValue } from "@bittery/client-runtime/client";
import type { ShownValue } from "../lib/field-detection/shown";

/** From the small window to the page. Neither says which Item, so a page learns nothing from it. */
export const LOOK_FOR_FIELDS = "bittery:look-for-fields";
export const FILL_IN = "bittery:fill-in";
/** The same for a new password. */
export const FILL_NEW = "bittery:fill-new";
/** Somebody has chosen a Login in this tab. If the page has an empty field for more of it, it asks. */
export const NEXT_STEP = "bittery:next-step";

/** Somebody wants to show the page's fields for these. */
export const POINT_AT_FIELDS = "bittery:point-at-fields";
export interface PointAtFields {
	type: typeof POINT_AT_FIELDS;
	values: ShownValue[];
}

export type FillKind = "login" | "card" | "person";

/** Which kind of Item has it. */
export const KIND_OF: Record<PageValue, FillKind> = {
	userName: "login",
	password: "login",
	oneTimeCode: "login",
	cardNumber: "card",
	cardName: "card",
	cardExpiry: "card",
	cardCvv: "card",
	name: "person",
	firstName: "person",
	lastName: "person",
	email: "person",
	phone: "person",
	street: "person",
	city: "person",
	state: "person",
	postalCode: "person",
	country: "person",
	dateOfBirth: "person",
};

export type OfferedValues = Partial<Record<FillKind, PageValue[]>>;

/** What a page says to the small window. */
export interface PageFields {
	/** All that it has fields for. */
	kinds: FillKind[];
	/** Which values of each kind it takes. */
	values: OfferedValues;
	/** It has a field for a new password. */
	takesNew: boolean;
	/**
	 * There is no field for a login, but one that Bittery cannot read. `changed` when somebody showed it
	 * before and the page looks different now.
	 */
	unclear: "new" | "changed" | null;
}

/** What somebody chose in the small window. */
interface Place {
	documentId?: string;
	url?: string;
}
export interface FillWish extends Place {
	guard?: import("@bittery/client-runtime/protocol").ItemEditGuard | null;
	tabId: number;
	/** Of the page that the window showed them. The tab may have gone on since. */
	origin: string;
	accountId: string;
	itemId: string;
	/** They saw that the Login belongs to another address. */
	isForeign: boolean;
	/** Nothing else goes over, neither here nor later. Of a card or a person it is what they have read. */
	only?: readonly PageValue[];
	/** They show the page's fields first, and that takes a while. */
	points?: boolean;
}

/** A new password that Bittery made for this page. */
export interface MadeWish extends Place {
	tabId: number;
	origin: string;
	made: string;
}

/** A new password comes from no Item. */
export type WantedValue = PageValue | "newPassword";

/** `ready` once the document waits for the page, then how it went. */
export type ToFillWindow = "ready" | "filled" | "nothing";

export type FromFillPage =
	| { type: "wanted"; values: WantedValue[] }
	/** After `NEXT_STEP`. `userName` is the one that the page shows. */
	| { type: "next"; values: PageValue[]; userName: string | null }
	| { type: "done" };

export type ToFillPage = { value: WantedValue; text: string }[];

import type {
	BiometricHardware,
	PageValue,
} from "@bittery/client-runtime/client";
import type { ShownValue } from "../lib/field-detection/shown";
import type { FillKind } from "./fill-messages";
import type { SaveAnswer } from "./save-messages";

/** To the page: open the list again at the field where it was. It answers whether that field is there. */
export const LIST_AGAIN = "bittery:list-again";

/** Which field somebody is to click next, or that they are done. */
export type PointStep = ShownValue | "done";

/** From the content script. */
export type OpenList =
	/** Somebody went into a field of this kind, or there is a question for them. */
	| { type: "open"; kind: "login" | "question" }
	/** The page has fields for these. */
	| { type: "open"; kind: "card" | "person"; values: PageValue[] }
	/** Into a field for a new password, which takes this many characters at most. */
	| { type: "open"; kind: "newPassword"; longest: number | null }
	/** They want to show the fields. */
	| { type: "open"; kind: "point"; step: PointStep };
export type FromListPage = OpenList | { type: "point"; step: PointStep };

export type ToListPage =
	/** There is something to show. Only the frame that knows `id` gets it. */
	| { type: "show"; id: string }
	/** The frame has drawn it, so high. */
	| { type: "height"; height: number }
	/** Somebody chose. The page may ask for its values now, once. */
	| { type: "fill" }
	| { type: "close"; isFieldNext: boolean };

export interface ListRow {
	title: string;
	note: string;
	vault: { color: string; icon: string | null; imageUrl: string | null };
	/** It was saved with https, and this page has no encryption. */
	losesEncryption: boolean;
}

/** What the list says. A name of an entry, never a secret. */
export type ListContent =
	/** With `gives` the rows say what goes into the page. */
	| { type: "rows"; kind: FillKind; rows: ListRow[]; gives: PageValue[] }
	/** With the way to open it, if that works without the window. */
	| { type: "locked"; biometrics: BiometricHardware | null }
	/** The address looks like the one of a saved login. */
	| { type: "similar"; isSuspicious: boolean }
	/** How long a new password can be here. */
	| { type: "newPassword"; length: number; longest: number };

export interface PointContent {
	type: "point";
	step: PointStep;
	host: string;
}

export type FromListFrame =
	| { type: "hello"; id: string }
	| { type: "height"; height: number }
	/** The place in `rows`. */
	| { type: "choose"; row: number }
	/** A new password like this. */
	| { type: "makePassword"; length: number; symbols: boolean }
	| { type: "openWindow" }
	/** With the desktop app where that is possible, and else with the window. */
	| { type: "unlock" }
	| { type: "answer"; answer: SaveAnswer }
	| { type: "close" };

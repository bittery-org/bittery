import type {
	BiometricHardware,
	PageValue,
} from "@bittery/client-runtime/client";
import type { ShownValue } from "../lib/field-detection/shown";
import type { Brightness } from "../lib/ground";
import type { FillKind } from "./fill-messages";
import type { LoginToChange, SaveAnswer, VaultFace } from "./save-messages";
import type { OnlyValue } from "./shortcut-messages";

/** To the page: open the list again at the field where it was. It answers whether that field is there. */
export const LIST_AGAIN = "bittery:list-again";

/** To the frame, from the content script alone: it stands somewhere else now. */
export const MOVED = "bittery:moved";

/** To the frame, from the content script: who it is, and how the website looks around it. */
export interface HelloFrame {
	id: string;
	brightness: Brightness | null;
}

/** Which field somebody is to click next, or that they are done. */
export type PointStep = ShownValue | "done";

/**
 * How many pixels of the screen one of the page has. The frame has as many, unless the page makes it smaller
 * or larger, and the page cannot change what the content script reads there.
 */
export type PageRatio = { type: "ratio"; ratio: number };

/** From the content script. */
export type OpenList =
	/** Somebody went into a field of this kind, or there is a question for them. */
	| { type: "open"; kind: "question" }
	/** With `only` nothing else goes into the page, and `isCode` stands for a field for a one-time code. */
	| { type: "open"; kind: "login"; only?: OnlyValue; isCode: boolean }
	/** The page has fields for these. */
	| { type: "open"; kind: "card" | "person"; values: PageValue[] }
	/** Into a field for a new password, which takes this many characters at most. */
	| { type: "open"; kind: "newPassword"; longest: number | null }
	/** They want to show the fields. */
	| { type: "open"; kind: "point"; step: PointStep };
export type FromListPage =
	| OpenList
	| PageRatio
	| { type: "point"; step: PointStep }
	/** Somebody writes into the field. */
	| { type: "filter"; text: string }
	/** They pressed Enter in the empty field, and want the row that is marked. */
	| { type: "take" };

export type ToListPage =
	/** There is something to show. Only the frame that knows `id` gets it. */
	| { type: "show"; id: string }
	/** Whether Enter in the empty field takes the first row now. */
	| { type: "marked"; isMarked: boolean }
	/** The frame has drawn it, so high. */
	| { type: "height"; height: number }
	/** Somebody chose. The page may ask for its values now, once. */
	| { type: "fill" }
	| { type: "close"; isFieldNext: boolean };

export interface ListRow {
	/** Its place among all of them, also of those that are not shown now. */
	at: number;
	title: string;
	note: string;
	vault: VaultFace;
	/** It was saved with https, and this page has no encryption. */
	losesEncryption: boolean;
}

export type CodeLogin = LoginToChange;

export type CodeStep =
	| { type: "offer" | "notFound" }
	/** The page has a code. `chosen` is the login that it names, if there is one. */
	| { type: "confirm"; chosen: number | null };

/** What the list says. A name of an entry, never a secret. */
export type ListContent =
	/** With `gives` the rows say what goes into the page. Enter in the field takes the marked one. */
	| {
			type: "rows";
			kind: FillKind;
			rows: ListRow[];
			gives: PageValue[];
			marked: number | null;
			/** What somebody has typed to find them. */
			query: string;
	  }
	/** With the way to open it, if that works without the window. */
	| { type: "locked"; biometrics: BiometricHardware | null }
	/** How long a new password can be here. */
	| { type: "newPassword"; length: number; longest: number }
	/** These logins have no one-time codes yet. */
	| { type: "code"; host: string; logins: CodeLogin[]; step: CodeStep };

export interface PointContent {
	type: "point";
	step: PointStep;
	host: string;
}

/** The frame knows whether somebody has seen the marked row for long enough. */
export type TakeMarked = { type: "take" };

export type FromListFrame =
	| { type: "hello"; id: string }
	| { type: "height"; height: number }
	/** `at` of the row. */
	| { type: "choose"; row: number }
	/** A new password like this. */
	| { type: "makePassword"; length: number; symbols: boolean }
	/** Bittery is to look for the QR code of the page. */
	| { type: "readCode" }
	/** The place in `logins`. */
	| { type: "setUpCode"; login: number }
	| { type: "openWindow" }
	/** With the desktop app where that is possible, and else with the window. */
	| { type: "unlock" }
	| { type: "answer"; answer: SaveAnswer }
	| { type: "close" };

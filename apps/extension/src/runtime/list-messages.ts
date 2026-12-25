import type { BiometricHardware } from "@bittery/client-runtime/client";
import type { FillKind } from "./fill-messages";
import type { SaveAnswer } from "./save-messages";

/** From the content script: somebody went into a field of this kind, or there is a question for them. */
export type FromListPage = { type: "open"; kind: FillKind | "question" };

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
	| { type: "rows"; kind: FillKind; rows: ListRow[] }
	/** With the way to open it, if that works without the window. */
	| { type: "locked"; biometrics: BiometricHardware | null }
	/** The address looks like the one of a saved login. */
	| { type: "similar"; isSuspicious: boolean };

export type FromListFrame =
	| { type: "hello"; id: string }
	| { type: "height"; height: number }
	/** The place in `rows`. */
	| { type: "choose"; row: number }
	| { type: "openWindow" }
	/** With the desktop app where that is possible, and else with the window. */
	| { type: "unlock" }
	| { type: "answer"; answer: SaveAnswer }
	| { type: "close" };

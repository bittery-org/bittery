/** From the content script: this was in the fields when somebody sent them. */
export interface SentLogin {
	/** Empty when the page did not ask for it. */
	userName: string;
	/** Empty when the page only asked for the name, and the password comes next. */
	password: string;
}

/** What the document of the Runtime asks a page, through the service worker. */
export const HAS_PASSWORD_FIELD = "bittery:has-password-field";
/** There is a question for the person. What it is stands in a frame, not in this message. */
export const SHOW_QUESTION = "bittery:show-question";

export interface PlaceToSave {
	accountId: string;
	vaultId: string;
	name: string;
	/** Everybody who would see it, this person included. */
	people: number;
}

export interface LoginToChange {
	title: string;
	userName: string;
	vaultName: string;
	/** Everybody else who would get the new password. */
	otherPeople: number;
}

/** Never the password itself. */
export type SaveContent =
	| { type: "saveLocked"; host: string; userName: string }
	| {
			type: "save";
			host: string;
			userName: string;
			places: PlaceToSave[];
			/** The one that Core suggests, in `places`. */
			suggested: number;
	  }
	| { type: "change"; host: string; logins: LoginToChange[] };

/** How it went. */
export type SaveOutcome = { type: "saved" } | { type: "failed" };

export type SaveAnswer =
	| { type: "save"; place: number; title: string }
	| { type: "change"; login: number }
	| { type: "notNow" };

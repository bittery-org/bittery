/** From the content script: this was in the fields when somebody sent them. */
export interface SentLogin {
	/** Empty when the page did not ask for it. */
	userName: string;
	/** Empty when the page only asked for the name, and the password comes next. */
	password: string;
}

/** What the offscreen document asks a page, through the service worker. */
export const HAS_PASSWORD_FIELD = "bittery:has-password-field";
/** There is a question for the person. What it is stands in a frame, not in this message. */
export const SHOW_QUESTION = "bittery:show-question";

/** The sign of a Vault. */
export interface VaultFace {
	color: string;
	icon: string | null;
	imageUrl: string | null;
}

export interface PlaceToSave {
	isPersonal?: boolean;
	accountId: string;
	vaultId: string;
	name: string;
	vault: VaultFace;
	/** Everybody who would see it, this person included. */
	people: number;
}

export interface LoginToChange {
	title: string;
	userName: string;
	vaultName: string;
	vault: VaultFace;
	/** Only where another one looks the same. */
	account: string | null;
	/** Everybody else who would get what is saved. */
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
			/** It is saved there already, and somebody may want it in another one. */
			isSaved?: true;
	  }
	/** With the way back, or to another Vault if nobody was asked. */
	| { type: "saved"; vaultName: string; next: "undo" | "move" | null }
	| { type: "change"; host: string; logins: LoginToChange[] };

/** Then the person can try again. */
export type SaveFailed = { type: "failed" };

export type SaveAnswer =
	| { type: "save"; place: number }
	| { type: "change"; login: number }
	| { type: "undo" }
	| { type: "move" }
	/** Not on this website, in this browser. */
	| { type: "never" }
	| { type: "notNow" };

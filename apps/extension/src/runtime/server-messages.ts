/**
 * A server that asks who somebody is before it shows a page (HTTP Basic and Digest Auth).
 *
 * browser <-> service worker <-> offscreen document (a Port) <-> small window
 */

import type { LoginForPage } from "@bittery/client-runtime/client";
import type { PlaceToSave } from "./save-messages";

export interface Credentials {
	username: string;
	password: string;
}

/** What the service worker says about one request of the browser. */
export type FromBrowser =
	/** The first time, and again each time the server has refused the last answer. */
	| { type: "asked"; tabId: number; address: string; realm: string }
	/** The server shows its page. */
	| { type: "letIn"; receipt: string; redirected: boolean };

/** `null` leaves it to the browser, which asks in its own way. */
export type ToBrowser =
	| { type: "answer"; credentials: Credentials | null }
	/** Somebody still thinks about it. Without a sign of life the browser ends the service worker. */
	| { type: "wait" };

/** What the small window shows. */
export type ServerQuestion = {
	host: string;
	/** What the server calls itself. It proves nothing. */
	realm: string;
	/** Without it others can read the password, and nothing goes by itself. */
	hasEncryption: boolean;
} & (
	| { type: "choose"; logins: LoginForPage[] }
	| {
			type: "new";
			places: PlaceToSave[];
			suggested: number;
			/** What the server has just refused. Nothing of it was saved. */
			refused: { userName: string; saves: boolean; place: number } | null;
	  }
	/** The server does not take this one any more. */
	| { type: "refused"; login: LoginForPage }
);

export type ToServerWindow =
	| { type: "asked"; question: ServerQuestion }
	/** Nobody asks right now. */
	| { type: "idle" }
	/** In these tabs the browser asks, and Bittery could answer instead. */
	| { type: "waiting"; tabs: { tabId: number; origin: string }[] }
	| { type: "ready" }
	/** The window can close. */
	| { type: "over" };

export type FromServerWindow =
	/** The window is there to show a question. Only then does its end count as an answer. */
	| { type: "open" }
	| { type: "look" }
	| { type: "choose"; login: number; byItself: boolean }
	| ({ type: "new"; saves: boolean; place: number } & Credentials)
	/** Another password for the login that was refused. */
	| { type: "correct"; password: string }
	/** To type it into the window of the browser. */
	| { type: "browser" }
	/** The page loads again, and then this login is the answer. */
	| {
			type: "expect";
			tabId: number;
			origin: string;
			accountId: string;
			itemId: string;
	  };

export const SERVER_PORT = "bittery:server";
export const SERVER_WINDOW_PORT = "bittery:server-window";

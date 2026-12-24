/**
 * What a website asks about passkeys, on its way through the Extension.
 *
 * page script <-> content script (window messages) <-> document of the Runtime (a Port) <-> small window
 */

import type {
	CreatedPasskey,
	PasskeyAssertion,
	PasskeyChoice,
} from "@bittery/client-runtime/client";

/** Bytes are base64url. Where it comes from is not in it: only the browser says that. */
export type PasskeyQuestion = {
	challenge: string;
	rpId: string | null;
	/** The website demands that the person proves who they are. */
	mustVerify: boolean;
} & (
	| { kind: "use"; allowed: string[] }
	| {
			kind: "create";
			rpName: string;
			userId: string;
			userName: string;
			userDisplayName: string;
			excluded: string[];
	  }
);

export type PasskeyOutcome =
	| { type: "used"; assertion: PasskeyAssertion }
	| { type: "created"; created: CreatedPasskey }
	/** The website knows a passkey that is here already. */
	| { type: "exists" }
	/** The person said no. */
	| { type: "refused" }
	/** Bittery has nothing to say, or the person wants another device. The browser asks as always. */
	| { type: "browser" };

export const PASSKEY_WINDOW_PORT = "bittery:passkey-window";

/** What the small window shows. */
export interface AskedPasskey {
	origin: string;
	question: PasskeyQuestion;
}

export type ToPasskeyWindow =
	/** `null` when no website asks. */
	{ type: "asked"; asked: AskedPasskey | null } | { type: "wrongPassword" };

export type PasskeyDecision =
	| { type: "choose"; choice: PasskeyChoice; masterPassword: string | null }
	| { type: "browser" };

/** Both ends of the window messages. Everything on the page can read and send them. */
export const FROM_PAGE = "bittery:passkey-asked";
export const TO_PAGE = "bittery:passkey-answered";

export type FromPage =
	| { source: typeof FROM_PAGE; id: string; question: PasskeyQuestion }
	| { source: typeof FROM_PAGE; id: string; question: null };

export interface ToPage {
	source: typeof TO_PAGE;
	id: string;
	/** `null` says that somebody listens. */
	outcome: PasskeyOutcome | null;
}

const isText = (value: unknown): value is string => typeof value === "string";
const areTexts = (value: unknown): value is string[] =>
	Array.isArray(value) && value.every(isText);

/** Takes over what a website may ask, and nothing else that it sent along. */
export function readQuestion(value: unknown): PasskeyQuestion | undefined {
	const asked = Object(value) as Record<string, unknown>;
	const { challenge, rpId, mustVerify } = asked;
	if (!isText(challenge) || !(rpId === null || isText(rpId))) return;
	const common = { challenge, rpId, mustVerify: mustVerify === true };
	if (asked.kind === "use" && areTexts(asked.allowed))
		return { ...common, kind: "use", allowed: asked.allowed };
	const { rpName, userId, userName, userDisplayName, excluded } = asked;
	if (
		asked.kind === "create" &&
		isText(rpName) &&
		isText(userId) &&
		isText(userName) &&
		isText(userDisplayName) &&
		areTexts(excluded)
	)
		return {
			...common,
			kind: "create",
			rpName,
			userId,
			userName,
			userDisplayName,
			excluded,
		};
}

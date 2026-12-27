/**
 * What a website asks about passkeys, on its way through the Extension.
 *
 * page script <-> content script (window messages) <-> service worker (a Port) <-> small window
 */

import type {
	BrowserAnswer,
	BrowserPasskey,
} from "@bittery/client-runtime/protocol";
export type PasskeyQuestion = BrowserPasskey;
export type PasskeyOutcome =
	| Extract<BrowserAnswer, { type: "used" | "created" | "exists" | "refused" }>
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

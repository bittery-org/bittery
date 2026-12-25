import type { RuntimeSessionSnapshot } from "@bittery/client-runtime/client";

/**
 * Why nothing of the Account is on this Device any more, if somebody ended it from elsewhere. Nobody did
 * anything here, so the page has to say what happened. Core knows the reason a moment before the Account
 * is closed, and until then it is still open.
 */
export function whyGivenUp({
	state,
	waitingReason,
}: Pick<RuntimeSessionSnapshot, "state" | "waitingReason">):
	| "deviceSignedOut"
	| "removedFromTeam"
	| "accountDeleted"
	| null {
	if (state !== "signedOut") return null;
	return waitingReason === "deviceSignedOut" ||
		waitingReason === "removedFromTeam" ||
		waitingReason === "accountDeleted"
		? waitingReason
		: null;
}

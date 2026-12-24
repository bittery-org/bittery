import type { RuntimeSessionSnapshot } from "@bittery/client-runtime/client";

/**
 * Why nothing of the Account is on this Device any more, if somebody ended it from elsewhere. Nobody did
 * anything here, so the page has to say what happened.
 */
export function whyGivenUp({
	waitingReason,
}: Pick<RuntimeSessionSnapshot, "waitingReason">):
	| "deviceSignedOut"
	| "removedFromTeam"
	| null {
	return waitingReason === "deviceSignedOut" ||
		waitingReason === "removedFromTeam"
		? waitingReason
		: null;
}

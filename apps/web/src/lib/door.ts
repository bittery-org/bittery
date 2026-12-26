import { readSecondPart } from "@bittery/shared/server-address";

const PAGE = "/open";

/**
 * What stands behind the `#` of `/open`. It is taken out of the address bar while this file loads, before
 * the router starts, so that the router keeps nothing of it and no later request can name it.
 */
let second = takeSecondPart();

function takeSecondPart() {
	if (typeof window === "undefined" || location.pathname !== PAGE) return null;
	const { hash } = location;
	if (hash !== "") history.replaceState(history.state, "", PAGE);
	return readSecondPart(hash);
}

/** Whoever pastes a whole address while this page is open changes only what stands behind the `#`. */
export function listenForAnotherAddress(listener: () => void): () => void {
	const changed = () => {
		if (location.hash === "") return;
		second = takeSecondPart();
		listener();
	};
	addEventListener("hashchange", changed);
	return () => removeEventListener("hashchange", changed);
}

/** Hands it out, and forgets it. */
export function secondPart() {
	const taken = second;
	second = null;
	return taken;
}

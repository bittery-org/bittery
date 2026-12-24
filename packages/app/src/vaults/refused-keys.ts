import { useSyncExternalStore } from "react";

const PLACE = "bittery_refused_vault_keys";
const listeners = new Set<() => void>();
/** Holds the answers where the browser forbids storage. */
let known: readonly string[] | null = null;

function read(): readonly string[] {
	if (known) return known;
	try {
		const stored: unknown = JSON.parse(localStorage.getItem(PLACE) ?? "[]");
		known = Array.isArray(stored) ? stored.map(String) : [];
	} catch {
		known = [];
	}
	return known;
}

function write(keyIds: readonly string[]) {
	known = keyIds;
	try {
		localStorage.setItem(PLACE, JSON.stringify(keyIds));
	} catch {
		// It holds until the page is loaded again.
	}
	for (const listener of listeners) listener();
}

const subscribe = (listener: () => void) => {
	listeners.add(listener);
	return () => {
		listeners.delete(listener);
	};
};
const none: readonly string[] = [];

/**
 * New keys of which somebody has said that nobody they know made them. This Device remembers it, so that
 * the question does not start from the beginning. Core saves nothing with such a key either way.
 */
export function useRefusedKeys() {
	const refused = useSyncExternalStore(subscribe, read, () => none);
	return {
		isRefused: (keyId: string) => refused.includes(keyId),
		refuse: (keyId: string) =>
			write([...read().filter((each) => each !== keyId), keyId]),
		accept: (keyId: string) => write(read().filter((each) => each !== keyId)),
	};
}

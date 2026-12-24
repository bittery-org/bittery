/**
 * What the tabs of one browser have to agree on: who is who, and that something changed.
 *
 * Everything that matters is stored, and Core compares it. A message only says that it is time to
 * look, so a tab that slept and missed it loses nothing.
 */

import type { ReplicaExecutor } from "../worker-runtime";

/** The Worker asks the page, because only the page can read what belongs to one tab. */
export const CLAIM_TAB = { type: "claimTab" } as const;

/** The page sends what has to arrive after it is gone. */
export const SEND_FROM_PAGE = "sendFromPage";

const TAB_KEY = "bittery_tab";
const CHANNEL = "bittery:local-data";
const RUNTIME_STORAGE = "bittery:runtime:";
/** Every tab reads the time of the last input when it needs it. */
const LAST_ACTIVITY = ":last-activity";
/** Core writes the type first, and a whole Replica is too much to parse for it. */
const IS_READ = /^\{"type":"load(Head)?"/;

/**
 * Gives this tab the lowest number that no open tab holds, so the Sessions of closed tabs are
 * replaced and do not pile up. A reload keeps the number. The browser frees it with the page.
 */
export async function claimTab(
	storage: Storage = sessionStorage,
	locks: LockManager | undefined = navigator.locks,
): Promise<string | undefined> {
	if (locks === undefined) return undefined;
	const previous = storage.getItem(TAB_KEY);
	if (previous !== null) {
		if (await hold(locks, previous)) return previous;
		// The browser copies this storage into a duplicated tab, with the Session of the other one.
		storage.clear();
	}
	for (let number = 1; ; number += 1) {
		const tab = String(number);
		if (!(await hold(locks, tab))) continue;
		storage.setItem(TAB_KEY, tab);
		return tab;
	}
}

function hold(locks: LockManager, tab: string): Promise<boolean> {
	return new Promise((resolve, reject) => {
		locks
			.request(`bittery:tab:${tab}`, { ifAvailable: true }, (lock) => {
				resolve(lock !== null);
				// Never released by hand: the lock is the sign that this tab is open.
				return lock === null ? undefined : new Promise<void>(() => {});
			})
			.catch(reject);
	});
}

/** Tells the other tabs that this one wrote to the shared database. */
export function announceChanges(
	executor: ReplicaExecutor,
	tab: () => string | undefined,
): ReplicaExecutor {
	const channel = new BroadcastChannel(CHANNEL);
	return {
		async invoke(requestJson) {
			const response = await executor.invoke(requestJson);
			// A read that is announced makes the other tab read too, and that never ends.
			if (!IS_READ.test(requestJson)) channel.postMessage(tab());
			return response;
		},
	};
}

/** Calls back when another tab stored something that Core should look at. */
export function onChangeInAnotherTab(
	tab: () => string | undefined,
	listener: () => void,
): () => void {
	const channel = new BroadcastChannel(CHANNEL);
	channel.onmessage = (event) => {
		if (event.data !== tab()) listener();
	};
	// The browser sends this to the other tabs only.
	const onStorage = ({ key }: StorageEvent) => {
		if (
			key === null ||
			(key.startsWith(RUNTIME_STORAGE) && !key.endsWith(LAST_ACTIVITY))
		)
			listener();
	};
	addEventListener("storage", onStorage);
	return () => {
		channel.close();
		removeEventListener("storage", onStorage);
	};
}

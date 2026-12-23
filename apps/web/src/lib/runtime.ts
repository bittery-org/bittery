/**
 * The one Runtime of this tab: a Worker, and the typed client over it.
 *
 * It is built above React, because its observations outlive every component. Loading this file neither
 * starts the Worker nor stores anything. `startRuntime` does, on the pages that work with an Account.
 */

import {
	createMemoryActiveAccountStorage,
	createRuntimeClient,
	createWebActiveAccountStorage,
} from "@bittery/client-runtime/client";
import {
	createWebClientRuntime,
	encodeRuntimeClientIdentity,
} from "@bittery/client-runtime/web";
import { nanoid } from "nanoid";
import { keepTabCurrent, reportActivity } from "./tab-lifecycle";

/** Missing in a prerender, and in a browser that forbids it. Core then says that it cannot store. */
const storage = browserStorage();

function browserStorage(): Storage | undefined {
	try {
		return window.localStorage;
	} catch {
		return undefined;
	}
}

const BROWSER_ID_KEY = "bittery_browser_id";

/**
 * The Server shows this browser as one Device by this id, and can revoke it as a whole. A Device
 * outlives a tab. Which tab this is goes separately, see `claimTab`: every tab has its own Session.
 */
function browserId(): string {
	const id = storage?.getItem(BROWSER_ID_KEY) ?? nanoid();
	storage?.setItem(BROWSER_ID_KEY, id);
	return id;
}

const composition = createWebClientRuntime({
	// Vite only sees a Worker entry when this `new URL` stands inside `new Worker`. The identity is the
	// name of the Worker, because a Worker cannot read `localStorage`.
	createWorker: () =>
		new Worker(new URL("./runtime.worker.ts", import.meta.url), {
			type: "module",
			name: encodeRuntimeClientIdentity({
				clientId: browserId(),
				platform: "web",
				version: import.meta.env.VITE_APP_VERSION ?? "0.0.0",
			}),
		}),
});

/** Single-use grants for the plaintext of one upload or download. */
export const { attachmentUploadSources, attachmentDownloadSinks } = composition;

export const runtimeClient = createRuntimeClient({
	transport: composition.runtime,
	activeAccount: storage
		? createWebActiveAccountStorage(storage)
		: createMemoryActiveAccountStorage(),
});

let started = false;

/**
 * Starts the Runtime of this tab, once. Every route that works with an Account calls it before it
 * loads. The page of a share link does not: whoever opens one needs no Account and leaves no trace.
 */
export function startRuntime(): void {
	if (started || typeof window === "undefined") return;
	started = true;
	// Never closed, so that a route can ask for the session before React mounts.
	runtimeClient.session().subscribe(() => undefined);
	keepTabCurrent(runtimeClient, composition.onChangeInAnotherTab);
	reportActivity(runtimeClient);
}

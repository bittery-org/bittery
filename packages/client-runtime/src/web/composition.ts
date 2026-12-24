/**
 * The Web main-thread composition root. The host keeps exactly one of these at module scope, above
 * React, because each one is a Worker and a Runtime of its own.
 *
 * Nothing here starts the Worker. `createSharedWorkerOwner` spawns it on the first request,
 * which is what lets the Web build prerender its HTML without a Worker global.
 */

import { WebHttpTransportExecutor } from "../web-http-transport-executor";
import { WebPlatformStorageHost } from "../web-platform-storage-host";
import {
	createSharedWorkerOwner,
	type SharedWorkerHandle,
	type SharedWorkerOwner,
} from "../worker/owner";
import { createWorkerRuntime, type WorkerRuntime } from "../worker-runtime";
import {
	CLAIM_TAB,
	claimTab,
	onChangeInAnotherTab,
	SEND_FROM_PAGE,
} from "./tabs";

export {
	decodeRuntimeClientIdentity,
	encodeRuntimeClientIdentity,
} from "./client-identity";

export interface WebClientRuntimeDeps {
	/**
	 * Spawns the Worker. The host passes a factory rather than a URL because a bundler only
	 * recognises a Worker entry when `new URL("./entry.ts", import.meta.url)` appears
	 * literally inside `new Worker(...)`; behind a variable it emits no chunk and the URL
	 * resolves to nothing. The literal therefore stays in the host module that owns the
	 * entry, and a test passes an in-process double through the same seam.
	 */
	createWorker: () => SharedWorkerHandle;
	/** Overrides the platform-storage reverse RPC. Tests use it; production does not. */
	handleHostRequest?: (payload: unknown) => Promise<unknown>;
}

export interface WebClientRuntime {
	runtime: WorkerRuntime;
	workerOwner: SharedWorkerOwner;
	/** Calls back when another tab stored something. `recheckDevice` then decides what it means. */
	onChangeInAnotherTab(listener: () => void): () => void;
	close(): Promise<void>;
}

export function createWebClientRuntime(
	deps: WebClientRuntimeDeps,
): WebClientRuntime {
	const platformStorage = new WebPlatformStorageHost();
	const http = new WebHttpTransportExecutor();
	const fallbackHostRequest =
		deps.handleHostRequest ?? platformStorage.invoke.bind(platformStorage);
	// A new Worker of the same page is still the same tab.
	let claiming: Promise<string | undefined> | undefined;
	let tab: string | undefined;
	const workerOwner = createSharedWorkerOwner({
		createWorker: deps.createWorker,
		handleHostRequest: (payload) => {
			const message = payload as {
				type?: unknown;
				requestJson?: unknown;
			} | null;
			if (message?.type === SEND_FROM_PAGE)
				return http.invoke(String(message.requestJson));
			if (message?.type === CLAIM_TAB.type) {
				claiming ??= claimTab().then((claimed) => {
					tab = claimed;
					return claimed;
				});
				return claiming;
			}
			return fallbackHostRequest(payload);
		},
	});
	const runtime = createWorkerRuntime(workerOwner.channel("runtime"), () =>
		workerOwner.close(),
	);
	return {
		workerOwner,
		runtime,
		onChangeInAnotherTab: (listener) =>
			onChangeInAnotherTab(() => tab, listener),
		close: runtime.close,
	};
}

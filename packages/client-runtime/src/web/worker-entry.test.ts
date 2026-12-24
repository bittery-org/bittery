import { beforeEach, describe, expect, test } from "bun:test";
import { IDBFactory } from "fake-indexeddb";

beforeEach(() =>
	Object.defineProperty(globalThis, "indexedDB", {
		configurable: true,
		value: new IDBFactory(),
	}),
);

import { WebObjectStorage } from "../web-files";
import type { RuntimeWasm } from "../worker-runtime";
import {
	serveWebRuntimeWorker,
	type WebRuntimeWorkerScope,
} from "./worker-entry";

class ScopeDouble implements WebRuntimeWorkerScope {
	readonly listeners: Array<(event: { data: unknown }) => void> = [];
	readonly posts: unknown[] = [];

	addEventListener(
		_type: "message",
		listener: (event: { data: unknown }) => void,
	): void {
		this.listeners.push(listener);
	}

	postMessage(message: unknown): void {
		this.posts.push(message);
		if (
			typeof message === "object" &&
			message !== null &&
			(message as { type?: unknown }).type === "host-request" &&
			(message as { payload?: { type?: unknown } }).payload?.type === "claimTab"
		) {
			const id = (message as { id: number }).id;
			queueMicrotask(() =>
				this.dispatch({
					type: "host-response",
					id,
					ok: true,
					value: "1",
				}),
			);
		}
	}

	dispatch(data: unknown): void {
		for (const listener of this.listeners) listener({ data });
	}
}

class RuntimeDouble {
	cancel(): void {}
	async close(): Promise<void> {}
	async open(): Promise<void> {}
	observe_json(): void {}
	request_json(): Promise<string> {
		return Promise.resolve("{}");
	}
	unobserve(): void {}
}

describe("Web Runtime Worker composition", () => {
	test("constructs the authenticated Runtime with the fixed executors of the Worker", async () => {
		const scope = new ScopeDouble();
		const runtime = new RuntimeDouble();
		let storage: unknown;
		serveWebRuntimeWorker(scope, {
			deviceTimerLivenessProbe: async () => undefined,
			authClient: { clientId: "client", platform: "web", version: "1" },
			loadWasm: async () =>
				({
					WebClientRuntime: {
						withConfiguredHost(
							_replica: unknown,
							_platformStorage: unknown,
							_http: unknown,
							_httpCancel: unknown,
							objectStorage: unknown,
						) {
							storage = objectStorage;
							return runtime;
						},
					},
				}) as unknown as RuntimeWasm,
		});

		scope.dispatch({
			type: "request",
			channel: "runtime",
			id: 1,
			payload: { type: "request", requestId: "start", requestJson: "{}" },
		});
		for (let turn = 0; storage === undefined && turn < 20; turn += 1) {
			await Promise.resolve();
		}

		expect(storage).toBeInstanceOf(WebObjectStorage);
	});
});

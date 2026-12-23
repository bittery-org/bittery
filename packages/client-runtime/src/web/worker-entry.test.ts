import { beforeEach, describe, expect, test } from "bun:test";
import { IDBFactory } from "fake-indexeddb";

beforeEach(() =>
	Object.defineProperty(globalThis, "indexedDB", {
		configurable: true,
		value: new IDBFactory(),
	}),
);

import { WebBinaryTransferExecutor } from "../web-binary-transfer-executor";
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
			["claimTab", "attachmentDownloadSinkRuntimeScope"].includes(
				String((message as { payload?: { type?: unknown } }).payload?.type),
			)
		) {
			const id = (message as { id: number }).id;
			queueMicrotask(() =>
				this.dispatch({
					type: "host-response",
					id,
					ok: true,
					value: "activated",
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
	begin_vault_export_output(): string {
		throw new Error("Unexpected Export output admission");
	}
	finish_vault_export_output(): void {
		throw new Error("Unexpected Export output cleanup");
	}
	unobserve(): void {}
}

describe("Web Runtime Worker composition", () => {
	test("constructs the authenticated Runtime with the fixed executors of the Worker", async () => {
		const scope = new ScopeDouble();
		const runtime = new RuntimeDouble();
		let ports: unknown[] = [];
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
							binary: unknown,
							_clientId: string,
							_platform: string,
							_version: string,
							downloadSink: unknown,
							uploadSource: unknown,
						) {
							ports = [binary, downloadSink, uploadSource];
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
		for (let turn = 0; ports.length === 0 && turn < 20; turn += 1) {
			await Promise.resolve();
		}

		expect(ports[0]).toBeInstanceOf(WebBinaryTransferExecutor);
		expect(Reflect.ownKeys(ports[1] ?? {})).toEqual(["invoke"]);
		expect(Reflect.ownKeys(ports[2] ?? {})).toEqual(["invoke"]);
	});

	test("a Runtime started after a failed one gets its own binary executor", async () => {
		const scope = new ScopeDouble();
		const binaries: WebBinaryTransferExecutor[] = [];
		const runtimes = [new RuntimeDouble(), new RuntimeDouble()];
		const [first] = runtimes;
		if (first === undefined) throw new Error("no Runtime");
		first.open = async () => {
			throw new Error("unavailable");
		};
		let loads = 0;
		serveWebRuntimeWorker(scope, {
			deviceTimerLivenessProbe: async () => undefined,
			authClient: { clientId: "client", platform: "web", version: "1" },
			loadWasm: async () => {
				const runtime = runtimes[loads++];
				if (runtime === undefined) throw new Error("unexpected reconstruction");
				return {
					WebClientRuntime: {
						withConfiguredHost(
							_replica: unknown,
							_platformStorage: unknown,
							_http: unknown,
							_httpCancel: unknown,
							binary: WebBinaryTransferExecutor,
						) {
							binaries.push(binary);
							runtime.close = async () => binary.close();
							return runtime;
						},
					},
				};
			},
		});
		const dispatch = (id: number, requestId: string) => {
			scope.dispatch({
				type: "request",
				channel: "runtime",
				id,
				payload: { type: "request", requestId, requestJson: "{}" },
			});
		};
		const response = async (id: number) => {
			for (let turn = 0; turn < 100; turn += 1) {
				const found = scope.posts.find(
					(post) =>
						typeof post === "object" &&
						post !== null &&
						(post as { type?: unknown }).type === "response" &&
						(post as { id?: unknown }).id === id,
				);
				if (found !== undefined) return found as { ok: boolean };
				await new Promise((resolve) => setTimeout(resolve, 1));
			}
			throw new Error(`Worker response ${id} did not arrive.`);
		};

		dispatch(1, "first");
		expect((await response(1)).ok).toBe(false);
		dispatch(2, "replacement");
		expect((await response(2)).ok).toBe(true);

		expect(binaries).toHaveLength(2);
		const runtimeScopes = scope.posts
			.filter(
				(post) =>
					typeof post === "object" &&
					post !== null &&
					(post as { type?: unknown }).type === "host-request" &&
					(post as { payload?: { type?: unknown } }).payload?.type ===
						"attachmentDownloadSinkRuntimeScope",
			)
			.map(
				(post) =>
					(
						post as {
							payload: { runtimeIncarnation: string; phase: string };
						}
					).payload,
			);
		expect(runtimeScopes.map(({ phase }) => phase)).toEqual([
			"prepare",
			"prepare",
			"commit",
		]);
		expect(
			new Set(runtimeScopes.map(({ runtimeIncarnation }) => runtimeIncarnation))
				.size,
		).toBe(2);
		expect(binaries[1]).not.toBe(binaries[0]);
		await expect(
			binaries[0]?.invoke('{"type":"cancelTransfer","transferId":"old"}'),
		).rejects.toThrow();
		await expect(
			binaries[1]?.invoke('{"type":"cancelTransfer","transferId":"new"}'),
		).resolves.toEqual({ controlResponseJson: '{"type":"cancelled"}' });
	});
});

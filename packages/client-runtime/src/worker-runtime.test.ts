import { describe, expect, test } from "bun:test";
import { createRuntimeClient } from "./client";
import {
	type FileSource,
	type FileTarget,
	WebObjectStorage,
} from "./web-files";
import {
	createRuntimeWorkerService,
	createWorkerRuntime,
	type RuntimeAnswer,
	type RuntimeWasm,
	type RuntimeWorkerServiceDeps,
} from "./worker-runtime";

/** Lets every pending microtask run, so anything that was going to start has started. */
const flush = () => new Promise<void>((resolve) => setTimeout(resolve, 0));
/** Every port the Worker needs. A test names only the ones it is about. */
function workerDeps(
	overrides: Partial<RuntimeWorkerServiceDeps> &
		Pick<RuntimeWorkerServiceDeps, "loadWasm">,
): RuntimeWorkerServiceDeps {
	return {
		executor: { invoke: async () => "{}" },
		platformStorageExecutor: { invoke: async () => "{}" },
		httpExecutor: { invoke: async () => "{}", cancel: () => undefined },
		objectStorage: new WebObjectStorage(),
		deviceTimerLivenessProbe: async () => undefined,
		authClient: { clientId: "client", platform: "web", version: "1" },
		...overrides,
	};
}

class RuntimeDouble {
	readonly cancelled: string[] = [];
	readonly observations = new Map<string, (projectionJson: string) => void>();
	readonly requests: Array<{ requestId: string; requestJson: string }> = [];
	closeCalls = 0;
	openCalls = 0;
	requestResult = Promise.resolve('{"type":"AuthenticationUnavailable"}');

	cancel(requestId: string): void {
		this.cancelled.push(requestId);
	}

	async close(): Promise<void> {
		this.closeCalls += 1;
	}

	async open(): Promise<void> {
		this.openCalls += 1;
	}

	observe_json(
		observationId: string,
		_requestJson: string,
		callback: (projectionJson: string) => void,
	): void {
		this.observations.set(observationId, callback);
		callback('{"type":"initial"}');
	}

	request_json(
		requestId: string,
		requestJson: string,
		_source: FileSource | undefined,
		_target: FileTarget,
	): Promise<string> {
		this.requests.push({ requestId, requestJson });
		return this.requestResult;
	}

	unobserve(observationId: string): void {
		this.observations.delete(observationId);
	}
}

function runtimeService(runtime: RuntimeDouble) {
	let persistenceInvocations = 0;
	let platformStorageInvocations = 0;
	const service = createRuntimeWorkerService(
		workerDeps({
			executor: {
				async invoke() {
					persistenceInvocations += 1;
					return "{}";
				},
			},
			platformStorageExecutor: {
				async invoke() {
					platformStorageInvocations += 1;
					return "{}";
				},
			},
			loadWasm: async () =>
				({
					WebClientRuntime: {
						withConfiguredHost: () => runtime,
					},
				}) as unknown as RuntimeWasm,
		}),
	);
	return {
		service,
		persistenceInvocations: () => persistenceInvocations,
		platformStorageInvocations: () => platformStorageInvocations,
	};
}

describe("Runtime worker service", () => {
	test("passes every serialized executor and opens once before serving commands", async () => {
		const runtime = new RuntimeDouble();
		const calls: string[] = [];
		let replicaInvoke: ((requestJson: string) => Promise<string>) | undefined;
		let platformInvoke: ((requestJson: string) => Promise<string>) | undefined;
		let httpInvoke: ((requestJson: string) => Promise<string>) | undefined;
		let httpCancel: ((dispatchId: string) => void) | undefined;
		const service = createRuntimeWorkerService(
			workerDeps({
				executor: {
					async invoke(requestJson) {
						calls.push(`replica:${requestJson}`);
						return "replica-result";
					},
				},
				platformStorageExecutor: {
					async invoke(requestJson) {
						calls.push(`platform:${requestJson}`);
						return "platform-result";
					},
				},
				httpExecutor: {
					async invoke(requestJson) {
						calls.push(`http:${requestJson}`);
						return "http-result";
					},
					cancel(dispatchId) {
						calls.push(`cancel:${dispatchId}`);
					},
				},
				loadWasm: async () => ({
					WebClientRuntime: {
						withConfiguredHost(replica, platform, invokeHttp, cancelHttp) {
							replicaInvoke = replica;
							platformInvoke = platform;
							httpInvoke = invokeHttp;
							httpCancel = cancelHttp;
							return runtime;
						},
					},
				}),
			}),
		);

		await Promise.all([
			service.request(
				{ type: "request", requestId: "one", requestJson: "{}" },
				new AbortController().signal,
				() => undefined,
			),
			service.request(
				{ type: "request", requestId: "two", requestJson: "{}" },
				new AbortController().signal,
				() => undefined,
			),
		]);

		expect(runtime.openCalls).toBe(1);
		expect(replicaInvoke).toBeFunction();
		expect(platformInvoke).toBeFunction();
		expect(httpInvoke).toBeFunction();
		expect(httpCancel).toBeFunction();
		expect(await replicaInvoke?.('{"type":"read"}')).toBe("replica-result");
		expect(await platformInvoke?.('{"type":"get"}')).toBe("platform-result");
		expect(await httpInvoke?.('{"dispatchId":"one"}')).toBe("http-result");
		httpCancel?.("one");
		expect(calls).toEqual([
			'replica:{"type":"read"}',
			'platform:{"type":"get"}',
			'http:{"dispatchId":"one"}',
			"cancel:one",
		]);
	});

	test("authenticated production passes the fixed ports of its host", async () => {
		const configured: unknown[] = [];
		const objectStorage = new WebObjectStorage();
		const service = createRuntimeWorkerService(
			workerDeps({
				objectStorage,
				authClient: {
					clientId: "bittery-web",
					platform: "web",
					version: "0.5.2",
				},
				claimTab: async () => "2",
				loadWasm: async () => ({
					WebClientRuntime: {
						withConfiguredHost(_replica, _platform, _http, _cancel, ...rest) {
							configured.push(...rest);
							return new RuntimeDouble();
						},
					},
				}),
			}),
		);
		await service.request(
			{ type: "request", requestId: "auth", requestJson: "{}" },
			new AbortController().signal,
			() => undefined,
		);
		expect(configured).toEqual([
			objectStorage,
			"bittery-web",
			"web",
			"0.5.2",
			"2",
		]);
	});

	test("a constructor that fails is reported without its details", async () => {
		const service = createRuntimeWorkerService(
			workerDeps({
				loadWasm: async () => ({
					WebClientRuntime: {
						withConfiguredHost: () => {
							throw new Error("timer unavailable");
						},
					},
				}),
			}),
		);
		await expect(
			service.request(
				{ type: "request", requestId: "construction", requestJson: "{}" },
				new AbortController().signal,
				() => undefined,
			),
		).rejects.toMatchObject({ code: "RUNTIME_START_FAILED" });
	});

	test("a file goes to Core with its request, and one comes back only when Core finished it", async () => {
		const runtime = new RuntimeDouble();
		const send = (requestId: string, file?: Blob) =>
			runtimeService(runtime).service.request(
				{
					type: "request",
					requestId,
					requestJson: "{}",
					...(file && { file }),
				},
				new AbortController().signal,
				() => undefined,
			);
		const read: string[] = [];
		runtime.request_json = async (requestId, _json, source, target) => {
			for (let part = await source?.read(3); part?.byteLength; ) {
				read.push(new TextDecoder().decode(part));
				part = await source?.read(3);
			}
			target.write(new TextEncoder().encode("opened"));
			if (requestId !== "refused") target.finish();
			target.discard();
			return "{}";
		};

		await send("upload", new Blob(["chosen"]));
		const downloaded = (await send("download")) as { file: Blob };
		const refused = await send("refused");

		expect(read).toEqual(["cho", "sen"]);
		expect(await downloaded.file.text()).toBe("opened");
		expect(refused).toEqual({ json: "{}" });
	});

	test("authenticated open and cleanup rejection stays terminal and redacted", async () => {
		const runtime = new RuntimeDouble();
		runtime.open = async () => {
			runtime.openCalls += 1;
			throw new Error("open leaked https://signed.example/open-secret");
		};
		runtime.close = async () => {
			runtime.closeCalls += 1;
			throw new Error("close leaked credential=close-secret");
		};
		let loads = 0;
		const service = createRuntimeWorkerService(
			workerDeps({
				loadWasm: async () => {
					loads += 1;
					return {
						WebClientRuntime: {
							withConfiguredHost: () => runtime,
						},
					};
				},
			}),
		);

		const firstFailure = await service
			.request(
				{ type: "request", requestId: "open-failure", requestJson: "{}" },
				new AbortController().signal,
				() => undefined,
			)
			.catch((error: unknown) => error);
		const secondFailure = await service
			.request(
				{ type: "request", requestId: "terminal", requestJson: "{}" },
				new AbortController().signal,
				() => undefined,
			)
			.catch((error: unknown) => error);
		const closeFailure = await service.close().catch((error: unknown) => error);

		for (const failure of [firstFailure, secondFailure, closeFailure]) {
			expect(failure).toMatchObject({
				code: "RUNTIME_START_FAILED",
				message: "The Runtime worker could not start.",
			});
			expect(String(failure)).not.toContain("signed.example");
			expect(String(failure)).not.toContain("credential");
		}
		expect(runtime.openCalls).toBe(1);
		expect(runtime.closeCalls).toBe(1);
		expect(loads).toBe(1);
	});

	test("close racing authenticated open and cleanup rejection stays terminal and redacted", async () => {
		const runtime = new RuntimeDouble();
		let rejectOpen!: (error: unknown) => void;
		let openStarted!: () => void;
		const started = new Promise<void>((resolve) => {
			openStarted = resolve;
		});
		runtime.open = () => {
			runtime.openCalls += 1;
			openStarted();
			return new Promise<void>((_resolve, reject) => {
				rejectOpen = reject;
			});
		};
		runtime.close = async () => {
			runtime.closeCalls += 1;
			throw new Error("cleanup leaked credential=close-secret");
		};
		let loads = 0;
		const service = createRuntimeWorkerService(
			workerDeps({
				loadWasm: async () => {
					loads += 1;
					return {
						WebClientRuntime: {
							withConfiguredHost: () => runtime,
						},
					};
				},
			}),
		);

		const requestFailure = service
			.request(
				{ type: "request", requestId: "pending-open", requestJson: "{}" },
				new AbortController().signal,
				() => undefined,
			)
			.catch((error: unknown) => error);
		await started;
		const closeFailure = service.close().catch((error: unknown) => error);
		rejectOpen(new Error("open leaked https://signed.example/open-secret"));

		const failures = [
			await requestFailure,
			await closeFailure,
			await service.close().catch((error: unknown) => error),
			await service
				.request(
					{ type: "request", requestId: "terminal", requestJson: "{}" },
					new AbortController().signal,
					() => undefined,
				)
				.catch((error: unknown) => error),
		];
		for (const failure of failures) {
			expect(failure).toMatchObject({
				code: "RUNTIME_START_FAILED",
				message: "The Runtime worker could not start.",
			});
			expect(String(failure)).not.toContain("signed.example");
			expect(String(failure)).not.toContain("credential");
		}
		expect(runtime.openCalls).toBe(1);
		expect(runtime.closeCalls).toBe(1);
		expect(loads).toBe(1);
	});

	test("awaits open before request and closes safely while startup is pending", async () => {
		let finishOpen!: () => void;
		const opened = new Promise<void>((resolve) => {
			finishOpen = resolve;
		});
		const runtime = new RuntimeDouble();
		runtime.open = async () => {
			runtime.openCalls += 1;
			await opened;
		};
		const { service } = runtimeService(runtime);
		const request = service.request(
			{ type: "observe", observationId: "pending", requestJson: "{}" },
			new AbortController().signal,
			() => undefined,
		);
		await Promise.resolve();
		await Promise.resolve();
		expect(runtime.observations.size).toBe(0);

		const close = service.close();
		finishOpen();
		await expect(request).rejects.toMatchObject({ code: "closed" });
		await close;

		expect(runtime.openCalls).toBe(1);
		expect(runtime.closeCalls).toBe(1);
		expect(runtime.observations.size).toBe(0);
	});

	test("retries startup after a failed open instead of memoizing the rejection", async () => {
		const failed = new RuntimeDouble();
		failed.open = async () => {
			failed.openCalls += 1;
			throw new Error("first startup failed");
		};
		const recovered = new RuntimeDouble();
		let loads = 0;
		const service = createRuntimeWorkerService(
			workerDeps({
				loadWasm: async () => {
					const runtime = loads++ === 0 ? failed : recovered;
					return {
						WebClientRuntime: {
							withConfiguredHost: () => runtime,
						},
					};
				},
			}),
		);

		await expect(
			service.request(
				{ type: "request", requestId: "first", requestJson: "{}" },
				new AbortController().signal,
				() => undefined,
			),
		).rejects.toThrow("first startup failed");
		expect(failed.closeCalls).toBe(1);

		expect(
			await service.request(
				{ type: "request", requestId: "retry", requestJson: "{}" },
				new AbortController().signal,
				() => undefined,
			),
		).toEqual({ json: '{"type":"AuthenticationUnavailable"}' });
		expect(loads).toBe(2);
		expect(recovered.openCalls).toBe(1);
	});

	test("close succeeds idempotently when a concurrent open fails", async () => {
		let rejectOpen!: (error: Error) => void;
		const opening = new Promise<void>((_resolve, reject) => {
			rejectOpen = reject;
		});
		const runtime = new RuntimeDouble();
		runtime.open = async () => {
			runtime.openCalls += 1;
			await opening;
		};
		const { service } = runtimeService(runtime);
		const command = service.request(
			{ type: "request", requestId: "opening", requestJson: "{}" },
			new AbortController().signal,
			() => undefined,
		);
		for (let turn = 0; runtime.openCalls === 0 && turn < 8; turn += 1) {
			await Promise.resolve();
		}

		const firstClose = service.close();
		const repeatedClose = service.close();
		expect(repeatedClose).toBe(firstClose);
		rejectOpen(new Error("startup failed while closing"));

		await expect(command).rejects.toThrow("startup failed while closing");
		await expect(firstClose).resolves.toBeUndefined();
		expect(runtime.closeCalls).toBe(1);
		await expect(
			service.request(
				{ type: "request", requestId: "late", requestJson: "{}" },
				new AbortController().signal,
				() => undefined,
			),
		).rejects.toMatchObject({ code: "closed" });
	});

	test("wipes a Device whose open cannot succeed", async () => {
		const wedged = new RuntimeDouble();
		wedged.requestResult = Promise.resolve(
			'{"type":"teardown","scope":{"type":"device"},"status":"complete","failures":[]}',
		);
		wedged.open = async () => {
			wedged.openCalls += 1;
			throw new Error("active Account has no durable Replica");
		};
		const { service } = runtimeService(wedged);

		const wiped = await service.request(
			{ type: "request", requestId: "wipe", requestJson: '{"type":"wipe"}' },
			new AbortController().signal,
			() => undefined,
		);

		expect(wiped).toEqual({
			json: '{"type":"teardown","scope":{"type":"device"},"status":"complete","failures":[]}',
		});
		expect(wedged.requests).toEqual([
			{ requestId: "wipe", requestJson: '{"type":"wipe"}' },
		]);
	});

	test("retires the wedged Runtime after a wipe so the next request opens a fresh one", async () => {
		const wedged = new RuntimeDouble();
		wedged.open = async () => {
			wedged.openCalls += 1;
			throw new Error("active Account has no durable Replica");
		};
		const recovered = new RuntimeDouble();
		let loads = 0;
		const service = createRuntimeWorkerService(
			workerDeps({
				loadWasm: async () => {
					const runtime = loads++ === 0 ? wedged : recovered;
					return {
						WebClientRuntime: {
							withConfiguredHost: () => runtime,
						},
					} as unknown as RuntimeWasm;
				},
			}),
		);

		await service.request(
			{ type: "request", requestId: "wipe", requestJson: '{"type":"wipe"}' },
			new AbortController().signal,
			() => undefined,
		);
		expect(wedged.closeCalls).toBe(1);

		expect(
			await service.request(
				{ type: "request", requestId: "after-wipe", requestJson: "{}" },
				new AbortController().signal,
				() => undefined,
			),
		).toEqual({ json: '{"type":"AuthenticationUnavailable"}' });
		expect(loads).toBe(2);
		expect(recovered.openCalls).toBe(1);
		expect(recovered.requests).toEqual([
			{ requestId: "after-wipe", requestJson: "{}" },
		]);
	});

	const wipeOutcome =
		'{"type":"teardown","scope":{"type":"device"},"status":"complete","failures":[]}';

	/**
	 * Puts an observation and a Device wipe on one wedged Runtime, with a wipe that stays in flight.
	 *
	 * Both requests await the same cached Runtime task, so the call order decides which continuation
	 * resumes first. `first` selects that order: the wipe must survive either one.
	 */
	async function wedgedWipeContention(first: "observe" | "wipe") {
		const wedged = new RuntimeDouble();
		const events: string[] = [];
		wedged.open = async () => {
			wedged.openCalls += 1;
			throw new Error("active Account has no durable Replica");
		};
		wedged.close = async () => {
			wedged.closeCalls += 1;
			events.push("close");
		};
		let finishWipe!: () => void;
		wedged.requestResult = new Promise<string>((resolve) => {
			finishWipe = () => resolve(wipeOutcome);
		});
		let loads = 0;
		const service = createRuntimeWorkerService(
			workerDeps({
				loadWasm: async () => {
					loads += 1;
					events.push(`load#${loads}`);
					return {
						WebClientRuntime: {
							withConfiguredHost: () => wedged,
						},
					} as unknown as RuntimeWasm;
				},
			}),
		);
		const observe = () =>
			service.request(
				{ type: "observe", observationId: "status", requestJson: "{}" },
				new AbortController().signal,
				() => undefined,
			);
		const wipe = () =>
			service.request(
				{ type: "request", requestId: "wipe", requestJson: '{"type":"wipe"}' },
				new AbortController().signal,
				() => undefined,
			);
		let observed: Promise<unknown>;
		let wiped: Promise<unknown>;
		if (first === "observe") {
			observed = observe();
			wiped = wipe();
		} else {
			wiped = wipe();
			observed = observe();
		}
		void observed.catch(() => undefined);
		return {
			events,
			finishWipe,
			loads: () => loads,
			observed,
			request: (requestId: string) =>
				service.request(
					{ type: "request", requestId, requestJson: "{}" },
					new AbortController().signal,
					() => undefined,
				),
			wedged,
			wiped,
		};
	}

	// The bug this protects against depends on which request registers first, so both orders run.
	for (const first of ["observe", "wipe"] as const) {
		test(`a concurrent request may not close the Runtime a wipe is using, ${first} first`, async () => {
			const contention = await wedgedWipeContention(first);

			await expect(contention.observed).rejects.toThrow(
				"active Account has no durable Replica",
			);
			expect(contention.wedged.closeCalls).toBe(0);

			contention.finishWipe();
			expect(await contention.wiped).toEqual({ json: wipeOutcome });
			expect(contention.wedged.closeCalls).toBe(1);
			expect(contention.events).toEqual(["load#1", "close"]);
			expect(contention.wedged.requests).toEqual([
				{ requestId: "wipe", requestJson: '{"type":"wipe"}' },
			]);
		});

		test(`no second Runtime opens over the storage a wipe is destroying, ${first} first`, async () => {
			const contention = await wedgedWipeContention(first);
			await expect(contention.observed).rejects.toThrow(
				"active Account has no durable Replica",
			);

			await expect(contention.request("late")).rejects.toThrow(
				"active Account has no durable Replica",
			);
			expect(contention.loads()).toBe(1);
			expect(contention.wedged.openCalls).toBe(1);

			contention.finishWipe();
			expect(await contention.wiped).toEqual({ json: wipeOutcome });
			expect(contention.loads()).toBe(1);
		});
	}

	test("only an exact Device wipe may use a Runtime that failed to open", async () => {
		for (const requestJson of [
			'{"type":"wipe","accountId":"account-1"}',
			'{"type":"removeAccount","accountId":"account-1"}',
			'{"type":"wipe"',
		]) {
			const wedged = new RuntimeDouble();
			wedged.open = async () => {
				wedged.openCalls += 1;
				throw new Error("active Account has no durable Replica");
			};
			const { service } = runtimeService(wedged);

			await expect(
				service.request(
					{ type: "request", requestId: "not-a-wipe", requestJson },
					new AbortController().signal,
					() => undefined,
				),
			).rejects.toThrow("active Account has no durable Replica");
			expect(wedged.requests).toEqual([]);
			expect(wedged.closeCalls).toBe(1);
		}
	});

	test("an observation may not use a Runtime that failed to open", async () => {
		const wedged = new RuntimeDouble();
		wedged.open = async () => {
			wedged.openCalls += 1;
			throw new Error("active Account has no durable Replica");
		};
		const { service } = runtimeService(wedged);

		await expect(
			service.request(
				{ type: "observe", observationId: "status", requestJson: "{}" },
				new AbortController().signal,
				() => undefined,
			),
		).rejects.toThrow("active Account has no durable Replica");
		expect(wedged.observations.size).toBe(0);
		expect(wedged.closeCalls).toBe(1);
	});

	/**
	 * A wedged Runtime whose `close()` stays in flight until the test releases it.
	 *
	 * Retiring it opens the window this suite protects: the cached Runtime is already gone, but the
	 * storage writes of its close are not finished.
	 */
	function gatedWedgedRetire() {
		const wedged = new RuntimeDouble();
		wedged.open = async () => {
			wedged.openCalls += 1;
			throw new Error("active Account has no durable Replica");
		};
		let releaseClose!: () => void;
		const closeGate = new Promise<void>((resolve) => {
			releaseClose = resolve;
		});
		wedged.close = async () => {
			wedged.closeCalls += 1;
			await closeGate;
		};
		const second = new RuntimeDouble();
		second.requestResult = Promise.resolve(wipeOutcome);
		let loads = 0;
		const service = createRuntimeWorkerService(
			workerDeps({
				loadWasm: async () => {
					const runtime = loads++ === 0 ? wedged : second;
					return {
						WebClientRuntime: {
							withConfiguredHost: () => runtime,
						},
					} as unknown as RuntimeWasm;
				},
			}),
		);
		const retiring = service.request(
			{ type: "request", requestId: "plain", requestJson: "{}" },
			new AbortController().signal,
			() => undefined,
		);
		void retiring.catch(() => undefined);
		return {
			loads: () => loads,
			releaseClose,
			retiring,
			second,
			service,
			wedged,
		};
	}

	test("no second Runtime opens while a retiring one is still closing", async () => {
		const gated = gatedWedgedRetire();
		await flush();
		expect(gated.wedged.closeCalls).toBe(1);

		const duringClose = gated.service.request(
			{ type: "request", requestId: "wipe", requestJson: '{"type":"wipe"}' },
			new AbortController().signal,
			() => undefined,
		);
		await flush();

		expect(gated.second.requests).toEqual([]);
		expect(gated.second.openCalls).toBe(0);
		expect(gated.loads()).toBe(1);

		gated.releaseClose();
		await expect(gated.retiring).rejects.toThrow(
			"active Account has no durable Replica",
		);
		expect(await duringClose).toEqual({ json: wipeOutcome });
		expect(gated.loads()).toBe(2);
		expect(gated.second.openCalls).toBe(1);
	});

	test("close waits for a retiring Runtime to finish closing", async () => {
		const gated = gatedWedgedRetire();
		await flush();
		expect(gated.wedged.closeCalls).toBe(1);

		let closed = false;
		const closeTask = gated.service.close().then(() => {
			closed = true;
		});
		await flush();
		expect(closed).toBe(false);

		gated.releaseClose();
		await closeTask;
		expect(closed).toBe(true);
		await expect(gated.retiring).rejects.toThrow(
			"active Account has no durable Replica",
		);
	});

	test("close reports the terminal failure when a retiring close fails", async () => {
		const wedged = new RuntimeDouble();
		wedged.open = async () => {
			wedged.openCalls += 1;
			throw new Error("active Account has no durable Replica");
		};
		let releaseClose!: () => void;
		const closeGate = new Promise<void>((resolve) => {
			releaseClose = resolve;
		});
		wedged.close = async () => {
			wedged.closeCalls += 1;
			await closeGate;
			throw new Error("close leaked credential=close-secret");
		};
		const service = createRuntimeWorkerService(
			workerDeps({
				loadWasm: async () =>
					({
						WebClientRuntime: {
							withConfiguredHost: () => wedged,
						},
					}) as unknown as RuntimeWasm,
			}),
		);

		const retiring = service.request(
			{ type: "request", requestId: "plain", requestJson: "{}" },
			new AbortController().signal,
			() => undefined,
		);
		void retiring.catch(() => undefined);
		await flush();
		expect(wedged.closeCalls).toBe(1);

		const closeTask = service.close();
		void closeTask.catch(() => undefined);
		releaseClose();

		await expect(closeTask).rejects.toMatchObject({
			code: "RUNTIME_START_FAILED",
		});
		// `close()` is memoized, so a later caller must see the same failed shutdown.
		await expect(service.close()).rejects.toMatchObject({
			code: "RUNTIME_START_FAILED",
		});
		await expect(retiring).rejects.toMatchObject({
			code: "RUNTIME_START_FAILED",
		});
	});

	test("a wipe reports success even when retiring its Runtime afterwards fails", async () => {
		const wedged = new RuntimeDouble();
		wedged.open = async () => {
			wedged.openCalls += 1;
			throw new Error("active Account has no durable Replica");
		};
		wedged.close = async () => {
			wedged.closeCalls += 1;
			throw new Error("close leaked credential=close-secret");
		};
		wedged.requestResult = Promise.resolve(wipeOutcome);
		const service = createRuntimeWorkerService(
			workerDeps({
				loadWasm: async () =>
					({
						WebClientRuntime: {
							withConfiguredHost: () => wedged,
						},
					}) as unknown as RuntimeWasm,
			}),
		);

		const wiped = await service.request(
			{ type: "request", requestId: "wipe", requestJson: '{"type":"wipe"}' },
			new AbortController().signal,
			() => undefined,
		);

		expect(wiped).toEqual({ json: wipeOutcome });
		expect(wedged.requests).toEqual([
			{ requestId: "wipe", requestJson: '{"type":"wipe"}' },
		]);
		expect(wedged.closeCalls).toBe(1);

		const later = await service
			.request(
				{ type: "request", requestId: "after-wipe", requestJson: "{}" },
				new AbortController().signal,
				() => undefined,
			)
			.catch((error: unknown) => error);
		expect(later).toMatchObject({
			code: "RUNTIME_START_FAILED",
			message: "The Runtime worker could not start.",
		});
	});

	test("close preserves an explicit failure from an opened Runtime", async () => {
		const runtime = new RuntimeDouble();
		runtime.close = async () => {
			runtime.closeCalls += 1;
			throw new Error("Runtime close failed");
		};
		const { service } = runtimeService(runtime);
		await service.request(
			{ type: "request", requestId: "opened", requestJson: "{}" },
			new AbortController().signal,
			() => undefined,
		);

		const close = service.close();
		expect(service.close()).toBe(close);
		await expect(close).rejects.toThrow("Runtime close failed");
		expect(runtime.closeCalls).toBe(1);
	});

	test("forwards an observation before the observe acknowledgement", async () => {
		const runtime = new RuntimeDouble();
		const { service } = runtimeService(runtime);
		const order: string[] = [];

		await service
			.request(
				{ type: "observe", observationId: "vault", requestJson: "{}" },
				new AbortController().signal,
				(value) => order.push(`notification:${JSON.stringify(value)}`),
			)
			.then(() => order.push("ack"));

		expect(order).toEqual([
			'notification:{"type":"observation","observationId":"vault","projectionJson":"{\\"type\\":\\"initial\\"}"}',
			"ack",
		]);
	});

	test("outer cancellation cancels only the matching Runtime request", async () => {
		const runtime = new RuntimeDouble();
		let finish!: (value: string) => void;
		runtime.requestResult = new Promise((resolve) => {
			finish = resolve;
		});
		const { service } = runtimeService(runtime);
		const first = new AbortController();
		const second = new AbortController();
		const firstCall = service.request(
			{ type: "request", requestId: "first", requestJson: "{}" },
			first.signal,
			() => undefined,
		);
		const secondCall = service.request(
			{ type: "request", requestId: "second", requestJson: "{}" },
			second.signal,
			() => undefined,
		);

		for (let turn = 0; runtime.requests.length < 2 && turn < 8; turn += 1) {
			await Promise.resolve();
		}
		first.abort();
		await Promise.resolve();
		expect(runtime.cancelled).toEqual(["first"]);
		finish("{}");
		await Promise.all([firstCall, secondCall]);
	});

	test("outer cancellation removes an observation created before its ACK", async () => {
		const runtime = new RuntimeDouble();
		const { service } = runtimeService(runtime);
		const controller = new AbortController();

		await service.request(
			{ type: "observe", observationId: "vault", requestJson: "{}" },
			controller.signal,
			() => controller.abort(),
		);

		expect(runtime.observations.has("vault")).toBe(false);
	});

	test("cold authentication failure does not invoke IndexedDB", async () => {
		const runtime = new RuntimeDouble();
		const state = runtimeService(runtime);

		expect(
			await state.service.request(
				{
					type: "request",
					requestId: "cold",
					requestJson: '{"type":"CreateItem"}',
				},
				new AbortController().signal,
				() => undefined,
			),
		).toEqual({ json: '{"type":"AuthenticationUnavailable"}' });
		expect(state.persistenceInvocations()).toBe(0);
	});

	test("close awaits the Runtime once and rejects commands outside the closed set", async () => {
		const runtime = new RuntimeDouble();
		const { service } = runtimeService(runtime);
		await expect(
			service.request(
				{ type: "bootstrap" },
				new AbortController().signal,
				() => undefined,
			),
		).rejects.toMatchObject({ code: "invalid-input" });
		await expect(
			service.request(
				{
					type: "request",
					requestId: "exact",
					requestJson: "{}",
					extra: true,
				},
				new AbortController().signal,
				() => undefined,
			),
		).rejects.toMatchObject({ code: "invalid-input" });
		await service.request(
			{ type: "request", requestId: "ready", requestJson: "{}" },
			new AbortController().signal,
			() => undefined,
		);

		await Promise.all([service.close(), service.close()]);
		expect(runtime.closeCalls).toBe(1);
	});

	test("close stays cold when no command initialized the Runtime", async () => {
		let loads = 0;
		const service = createRuntimeWorkerService(
			workerDeps({
				loadWasm: async () => {
					loads += 1;
					throw new Error("must stay cold");
				},
			}),
		);

		await service.close();
		expect(loads).toBe(0);
		await expect(
			service.request(
				{ type: "request", requestId: "late", requestJson: "{}" },
				new AbortController().signal,
				() => undefined,
			),
		).rejects.toMatchObject({ code: "closed" });
		expect(loads).toBe(0);
	});
});

describe("Runtime main-thread facade", () => {
	test("installs before observe, and ignores unknown or late IDs", async () => {
		let subscriber: ((value: unknown) => void) | undefined;
		const requests: unknown[] = [];
		const worker = {
			close: async () => undefined,
			async request<T = unknown>(payload: unknown): Promise<T> {
				requests.push(payload);
				if ((payload as { type?: string }).type === "observe") {
					subscriber?.({
						type: "observation",
						observationId: "vault",
						projectionJson: "initial",
					});
				}
				return undefined as T;
			},
			subscribe(listener: (value: unknown) => void) {
				subscriber = listener;
				return () => {
					subscriber = undefined;
				};
			},
		};
		const runtime = createWorkerRuntime(worker);
		const first: string[] = [];

		await runtime.observe("vault", "{}", (value) => first.push(value));
		subscriber?.({
			type: "observation",
			observationId: "unknown",
			projectionJson: "ignored",
		});
		await runtime.unobserve("vault");
		subscriber?.({
			type: "observation",
			observationId: "vault",
			projectionJson: "late",
		});

		expect(first).toEqual(["initial"]);
		expect(requests.at(-1)).toEqual({
			type: "unobserve",
			observationId: "vault",
		});
	});

	test("rejects a duplicate observation id and leaves the first listener alone", async () => {
		let subscriber: ((value: unknown) => void) | undefined;
		const requests: unknown[] = [];
		const worker = {
			close: async () => undefined,
			async request<T = unknown>(payload: unknown): Promise<T> {
				requests.push(payload);
				return undefined as T;
			},
			subscribe(listener: (value: unknown) => void) {
				subscriber = listener;
				return () => {
					subscriber = undefined;
				};
			},
		};
		const runtime = createWorkerRuntime(worker);
		const first: string[] = [];
		const second: string[] = [];

		await runtime.observe("vault", "{}", (value) => first.push(value));
		await expect(
			runtime.observe("vault", "{}", (value) => second.push(value)),
		).rejects.toMatchObject({ code: "invalid-input" });

		subscriber?.({
			type: "observation",
			observationId: "vault",
			projectionJson: "kept",
		});

		expect(first).toEqual(["kept"]);
		expect(second).toEqual([]);
		// The rejected duplicate posts nothing, so it cannot close the live observation.
		expect(requests).toEqual([
			{ type: "observe", observationId: "vault", requestJson: "{}" },
		]);
	});

	test("cancel before observe ACK removes the listener and compensates with unobserve", async () => {
		let subscriber: ((value: unknown) => void) | undefined;
		const commands: unknown[] = [];
		const worker = {
			close: async () => undefined,
			request<T = unknown>(
				payload: unknown,
				options?: { signal?: AbortSignal },
			): Promise<T> {
				commands.push(payload);
				if ((payload as { type?: string }).type === "unobserve") {
					return Promise.resolve(undefined as T);
				}
				return new Promise<T>((_resolve, reject) =>
					options?.signal?.addEventListener(
						"abort",
						() =>
							reject(
								Object.assign(new Error("cancelled"), { code: "cancelled" }),
							),
						{ once: true },
					),
				);
			},
			subscribe(listener: (value: unknown) => void) {
				subscriber = listener;
				return () => {
					subscriber = undefined;
				};
			},
		};
		const runtime = createWorkerRuntime(worker);
		const controller = new AbortController();
		const projections: string[] = [];
		const observing = runtime.observe(
			"vault",
			"{}",
			(value) => projections.push(value),
			{ signal: controller.signal },
		);

		controller.abort();
		await expect(observing).rejects.toMatchObject({ code: "cancelled" });
		subscriber?.({
			type: "observation",
			observationId: "vault",
			projectionJson: "late",
		});

		expect(projections).toEqual([]);
		expect(commands.at(-1)).toEqual({
			type: "unobserve",
			observationId: "vault",
		});
	});
});
test("a start that fails reports unavailable storage to the session", async () => {
	const core = new RuntimeDouble();
	core.open = async () => {
		throw Object.assign(new Error("stored row invalid"), {
			code: "STORAGE_UNAVAILABLE",
		});
	};
	const { service } = runtimeService(core);
	const signal = new AbortController().signal;
	const send = (command: object) => service.request(command, signal, () => {});
	const client = createRuntimeClient({
		transport: {
			request: async (requestId, requestJson) =>
				(await send({
					type: "request",
					requestId,
					requestJson,
				})) as RuntimeAnswer,
			observe: async (observationId, requestJson) => {
				await send({ type: "observe", observationId, requestJson });
			},
			unobserve: async (observationId) => {
				await send({ type: "unobserve", observationId });
			},
			close: service.close,
		},
	});
	const unsubscribe = client.session().subscribe(() => {});
	await flush();
	expect(client.session().getSnapshot()).toMatchObject({
		state: "unavailable",
		code: "STORAGE_UNAVAILABLE",
	});
	unsubscribe();
	await service.close();
});

for (const type of ["inspectLocalData", "resetLocalData"]) {
	test(`${type} reaches a Runtime that could not open, and the next request starts a new one`, async () => {
		const broken = new RuntimeDouble();
		broken.open = async () => {
			throw new Error("unreadable");
		};
		const fresh = new RuntimeDouble();
		let loads = 0;
		const service = createRuntimeWorkerService(
			workerDeps({
				loadWasm: async () => {
					const runtime = loads++ === 0 ? broken : fresh;
					return {
						WebClientRuntime: {
							withConfiguredHost: () => runtime,
						},
					};
				},
			}),
		);
		const send = (request: object) =>
			service.request(
				{
					type: "request",
					requestId: "id",
					requestJson: JSON.stringify(request),
				},
				new AbortController().signal,
				() => {},
			);
		await send({ type });
		expect(broken.requests).toHaveLength(1);
		expect(broken.closeCalls).toBe(1);
		await send({ type: "runtimeStatus" });
		expect(fresh.openCalls).toBe(1);
		await service.close();
	});
}

test("the databases close only after the Runtime has drained", async () => {
	const events: string[] = [];
	const core = new RuntimeDouble();
	core.close = async () => {
		await flush();
		events.push("runtime");
	};
	const service = createRuntimeWorkerService(
		workerDeps({
			storage: {
				open: async () => {},
				claim: async () => {},
				recreate: async () => {},
				turn: async () => undefined,
				close: async () => {
					events.push("databases");
				},
			},
			loadWasm: async () => ({
				WebClientRuntime: {
					withConfiguredHost: () => core,
				},
			}),
		}),
	);
	await service.request(
		{ type: "request", requestId: "any", requestJson: "{}" },
		new AbortController().signal,
		() => {},
	);
	await service.close();
	expect(events).toEqual(["runtime", "databases"]);
});

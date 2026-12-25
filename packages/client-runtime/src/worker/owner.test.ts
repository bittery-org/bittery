import { describe, expect, test } from "bun:test";
import { createWorkerHostRpc, type WorkerHostRpc } from "./host-rpc";
import { createSharedWorkerOwner, type SharedWorkerHandle } from "./owner";
import {
	serveWorker,
	type WorkerRouterScope,
	type WorkerService,
} from "./router";

/** Stands in for a `KeyRef`: an opaque token whose prototype is not `Object.prototype`. */
class OpaqueTokenDouble {}

function deferred<T>() {
	let resolve!: (value: T) => void;
	const promise = new Promise<T>((done) => {
		resolve = done;
	});
	return { promise, resolve };
}

const flush = () => new Promise<void>((resolve) => setTimeout(resolve, 0));

class WorkerDouble implements SharedWorkerHandle {
	onmessage: ((event: MessageEvent) => void) | null = null;
	onmessageerror: ((event: MessageEvent) => void) | null = null;
	onerror: ((event: ErrorEvent) => void) | null = null;
	terminateCalls = 0;
	onTerminate: (() => void) | null = null;
	onPostToMain: ((message: unknown) => void) | null = null;
	onPostToWorker: ((message: unknown) => void) | null = null;
	nextPostFailure: Error | null = null;
	nextWorkerPostFailure: Error | null = null;
	readonly requests: number[] = [];
	readonly host: WorkerHostRpc;
	private readonly listeners = new Set<(event: { data: unknown }) => void>();

	constructor(
		service: WorkerService | ((host: WorkerHostRpc) => WorkerService),
	) {
		const scope: WorkerRouterScope = {
			addEventListener: (_type, listener) => {
				this.listeners.add(listener);
			},
			postMessage: (message) => {
				if (this.nextWorkerPostFailure !== null) {
					const failure = this.nextWorkerPostFailure;
					this.nextWorkerPostFailure = null;
					throw failure;
				}
				const copy = structuredClone(message);
				this.onPostToMain?.(copy);
				queueMicrotask(() =>
					this.onmessage?.(new MessageEvent("message", { data: copy })),
				);
			},
		};
		this.host = createWorkerHostRpc(scope);
		serveWorker(
			scope,
			typeof service === "function" ? service(this.host) : service,
		);
	}

	postMessage(message: unknown): void {
		if (this.nextPostFailure !== null) {
			const failure = this.nextPostFailure;
			this.nextPostFailure = null;
			throw failure;
		}
		const copy = structuredClone(message);
		this.onPostToWorker?.(copy);
		if (
			typeof copy === "object" &&
			copy !== null &&
			(copy as { type?: unknown }).type === "request"
		) {
			this.requests.push((copy as { id: number }).id);
		}
		queueMicrotask(() => {
			for (const listener of this.listeners) listener({ data: copy });
		});
	}

	terminate(): void {
		this.terminateCalls += 1;
		this.onTerminate?.();
	}

	fail(message: string): void {
		this.onerror?.(new ErrorEvent("error", { message }));
	}

	failMessage(): void {
		this.onmessageerror?.(new MessageEvent("messageerror"));
	}

	emitToMain(message: unknown): void {
		this.onmessage?.(new MessageEvent("message", { data: message }));
	}

	emitToWorker(message: unknown): void {
		for (const listener of this.listeners) listener({ data: message });
	}
}

describe("shared worker RPC", () => {
	test("malformed reverse RPC is settled once without escaping the message boundary", async () => {
		const worker = new WorkerDouble({ request: async () => "ready" });
		const responses: unknown[] = [];
		worker.onPostToWorker = (message) => {
			if ((message as { type?: unknown }).type === "host-response") {
				responses.push(message);
			}
		};
		let hostCalls = 0;
		const owner = createSharedWorkerOwner({
			createWorker: () => worker,
			handleHostRequest: async () => {
				hostCalls += 1;
				return "must-not-run";
			},
		});
		expect(await owner.request<string>({})).toBe("ready");

		expect(() =>
			worker.emitToMain({ type: "host-request", id: 41, payload: new Map() }),
		).not.toThrow();
		await flush();

		expect(hostCalls).toBe(0);
		expect(responses).toEqual([
			{
				type: "host-response",
				id: 41,
				ok: false,
				code: "invalid-input",
				message:
					"The worker boundary accepts only plain data, files and byte arrays.",
			},
		]);
		await owner.close();
	});

	test("subscriptions receive clone-safe notifications until detached", async () => {
		const worker = new WorkerDouble({
			request: async (_payload, _signal, notify) => {
				notify({ observationId: "known", bytes: new Uint8Array([1, 2]) });
				return "observing";
			},
		});
		const owner = createSharedWorkerOwner({
			createWorker: () => worker,
		});
		const notifications: unknown[] = [];
		const detach = owner.subscribe((value) => notifications.push(value));

		expect(await owner.request<string>({})).toBe("observing");
		await Promise.resolve();
		expect(notifications).toEqual([
			{ observationId: "known", bytes: new Uint8Array([1, 2]) },
		]);

		detach();
		worker.emitToMain({
			type: "notification",
			value: { observationId: "late" },
		});
		expect(notifications).toHaveLength(1);
	});

	test("one worker correlates reverse-order replies", async () => {
		const answers = [deferred<unknown>(), deferred<unknown>()];
		let workersCreated = 0;
		const worker = new WorkerDouble({
			request: (payload) =>
				answers[payload as number]?.promise ?? Promise.reject(),
		});
		const owner = createSharedWorkerOwner({
			createWorker: () => {
				workersCreated += 1;
				return worker;
			},
		});

		const first = owner.request(0);
		const second = owner.request(1);
		answers[1]?.resolve("second");
		answers[0]?.resolve("first");

		expect(await second).toBe("second");
		expect(await first).toBe("first");
		expect(workersCreated).toBe(1);
		expect(worker.requests).toEqual([0, 1]);
	});

	test("a caller cancels only its own request", async () => {
		const workerCancelled = deferred<void>();
		const worker = new WorkerDouble({
			request: async (payload, signal) => {
				if (payload !== "slow") return "still-live";
				await new Promise<void>((resolve) =>
					signal.addEventListener("abort", () => resolve(), { once: true }),
				);
				workerCancelled.resolve();
			},
		});
		const owner = createSharedWorkerOwner({ createWorker: () => worker });
		const controller = new AbortController();
		const request = owner.request("slow", { signal: controller.signal });
		await Promise.resolve();

		controller.abort();

		await expect(request).rejects.toMatchObject({ code: "cancelled" });
		await workerCancelled.promise;
		expect(await owner.request<string>("quick")).toBe("still-live");
	});

	test("a worker crash rejects every pending call", async () => {
		const work = deferred<unknown>();
		const worker = new WorkerDouble({ request: async () => work.promise });
		const owner = createSharedWorkerOwner({ createWorker: () => worker });
		const failures = [owner.request({}), owner.request({})].map((request) =>
			request.catch((error: unknown) => error),
		);

		worker.fail("shared worker crashed");

		expect(await Promise.all(failures)).toEqual([
			expect.objectContaining({
				code: "backend-failure",
				message: "shared worker crashed",
			}),
			expect.objectContaining({
				code: "backend-failure",
				message: "shared worker crashed",
			}),
		]);
		await expect(owner.request({})).rejects.toMatchObject({
			code: "backend-failure",
		});
		await expect(owner.close()).rejects.toMatchObject({
			code: "backend-failure",
			message: "shared worker crashed",
		});
		expect(worker.terminateCalls).toBe(1);
		expect(worker.onmessage).toBeNull();
		expect(worker.onerror).toBeNull();
		work.resolve(undefined);
	});

	test("forbidden structured-clone shapes are rejected before a worker starts", async () => {
		let workersCreated = 0;
		const owner = createSharedWorkerOwner({
			createWorker: () => {
				workersCreated += 1;
				return new WorkerDouble({ request: async (payload) => payload });
			},
		});

		const keyRef = new OpaqueTokenDouble();
		const forbidden = [
			() => undefined,
			new Error("secret detail"),
			new AbortController().signal,
			new Request("https://bittery.test"),
			new Response("secret body"),
			keyRef,
		];
		for (const value of forbidden) {
			await expect(owner.request({ nested: value })).rejects.toMatchObject({
				code: "invalid-input",
			});
		}
		expect(workersCreated).toBe(0);
	});

	test("close waits for the worker ACK before terminating and is idempotent", async () => {
		const mayClose = deferred<void>();
		let serviceCloseCalls = 0;
		const worker = new WorkerDouble({
			request: async () => "ready",
			close: async () => {
				serviceCloseCalls += 1;
				await mayClose.promise;
			},
		});
		const owner = createSharedWorkerOwner({ createWorker: () => worker });
		expect(await owner.request<string>({})).toBe("ready");

		const first = owner.close();
		const second = owner.close();
		await Promise.resolve();
		worker.emitToMain({ type: "close-ack", id: 0, ok: false });
		expect(worker.terminateCalls).toBe(0);
		mayClose.resolve();
		await Promise.all([first, second]);

		expect(serviceCloseCalls).toBe(1);
		expect(worker.terminateCalls).toBe(1);
		await owner.close();
		expect(worker.terminateCalls).toBe(1);
	});

	test("the Worker can still ask the page while it closes", async () => {
		const events: string[] = [];
		const worker = new WorkerDouble((host) => ({
			request: async () => "ready",
			close: async () => void events.push(await host.request("write")),
		}));
		worker.onTerminate = () => events.push("terminated");
		const owner = createSharedWorkerOwner({
			createWorker: () => worker,
			handleHostRequest: async (payload) => `${payload} done`,
		});
		await owner.request({});

		await owner.close();

		expect(events).toEqual(["write done", "terminated"]);
		await expect(owner.request({})).rejects.toMatchObject({
			code: "closed",
		});
	});

	test("a Worker that is lost while it closes fails the close", async () => {
		for (const lose of [
			(worker: WorkerDouble) => worker.fail("lost"),
			(worker: WorkerDouble) => worker.failMessage(),
		]) {
			const worker = new WorkerDouble({
				request: async () => "ready",
				close: () => new Promise<void>(() => {}),
			});
			const owner = createSharedWorkerOwner({ createWorker: () => worker });
			await owner.request({});
			const close = owner.close();
			lose(worker);
			await expect(close).rejects.toMatchObject({ code: "backend-failure" });
			expect(worker.terminateCalls).toBe(1);
		}
	});

	test("every subscriber hears once that the Worker is lost, and nothing after it", async () => {
		const worker = new WorkerDouble({ request: async () => "ready" });
		const owner = createSharedWorkerOwner({ createWorker: () => worker });
		const events: unknown[] = [];
		owner.subscribe(
			() => undefined,
			() => {
				throw new Error("a listener that throws");
			},
		);
		owner.subscribe(
			(value) => events.push(value),
			({ message }) => events.push(message),
		);
		await owner.request({});
		const late = worker.onmessage;

		worker.fail("lost");
		worker.failMessage();
		late?.(
			new MessageEvent("message", {
				data: { type: "notification", value: "late" },
			}),
		);

		expect(events).toEqual(["lost"]);
	});

	test("a file crosses in both directions", async () => {
		const worker = new WorkerDouble({ request: async (payload) => payload });
		const owner = createSharedWorkerOwner({ createWorker: () => worker });
		const { file } = await owner.request<{ file: Blob }>({
			file: new Blob(["scan"]),
		});
		expect(await file.text()).toBe("scan");
	});

	test("unknown messages on either side are ignored", async () => {
		const worker = new WorkerDouble({ request: async () => "healthy" });
		const owner = createSharedWorkerOwner({ createWorker: () => worker });
		expect(await owner.request<string>({})).toBe("healthy");

		worker.emitToMain(null);
		worker.emitToMain({
			type: "response",
			id: 42,
			ok: true,
			value: "late",
		});
		worker.emitToWorker(new Error("not wire data"));

		expect(await owner.request<string>({})).toBe("healthy");
	});

	test("a synchronous postMessage failure rejects only that pending call", async () => {
		const worker = new WorkerDouble({ request: async () => "healthy" });
		const owner = createSharedWorkerOwner({ createWorker: () => worker });
		expect(await owner.request<string>({})).toBe("healthy");
		worker.nextPostFailure = new Error("postMessage failed");

		await expect(owner.request({})).rejects.toMatchObject({
			code: "backend-failure",
			message: "postMessage failed",
		});
		expect(await owner.request<string>({})).toBe("healthy");
	});

	test("byte buffers are copied in both directions without detaching", async () => {
		const received = deferred<Uint8Array>();
		const reply = deferred<unknown>();
		const worker = new WorkerDouble({
			request: async (payload) => {
				received.resolve((payload as { bytes: Uint8Array }).bytes);
				return reply.promise;
			},
		});
		const owner = createSharedWorkerOwner({ createWorker: () => worker });
		const source = new Uint8Array([1, 2, 3]);
		const response = owner.request<{ bytes: Uint8Array }>({
			bytes: source,
		});
		source[0] = 9;
		const workerBytes = await received.promise;
		expect([...workerBytes]).toEqual([1, 2, 3]);
		expect(source.byteLength).toBe(3);

		const workerReply = new Uint8Array([4, 5, 6]);
		reply.resolve({ bytes: workerReply });
		const result = await response;
		workerReply[0] = 8;

		expect([...result.bytes]).toEqual([4, 5, 6]);
		expect(workerReply.byteLength).toBe(3);
	});

	test("worker host requests use an independent id space and correlate reverse-order replies", async () => {
		const first = deferred<unknown>();
		const second = deferred<unknown>();
		const worker = new WorkerDouble((host) => ({
			request: async () => {
				const answers = await Promise.all([
					host.request({ hostCall: "first" }),
					host.request({ hostCall: "second" }),
				]);
				return answers;
			},
		}));
		const seen: unknown[] = [];
		const owner = createSharedWorkerOwner({
			createWorker: () => worker,
			handleHostRequest: async (payload) => {
				seen.push(payload);
				return (payload as { hostCall: string }).hostCall === "first"
					? first.promise
					: second.promise;
			},
		});

		const result = owner.request<unknown[]>({ productCall: true });
		await Promise.resolve();
		await Promise.resolve();
		second.resolve("second-answer");
		first.resolve("first-answer");

		expect(await result).toEqual(["first-answer", "second-answer"]);
		expect(seen).toEqual([{ hostCall: "first" }, { hostCall: "second" }]);
		expect(worker.requests).toEqual([0]);
	});

	test("a missing host handler fails closed without affecting later product requests", async () => {
		const worker = new WorkerDouble((host) => ({
			request: async (payload) =>
				(payload as { useHost?: boolean }).useHost
					? host.request("needed")
					: "healthy",
		}));
		const owner = createSharedWorkerOwner({ createWorker: () => worker });

		await expect(owner.request({ useHost: true })).rejects.toMatchObject({
			code: "closed",
		});
		expect(await owner.request<string>({})).toBe("healthy");
	});

	test("host requests and responses enforce the same clone-safe vocabulary", async () => {
		const worker = new WorkerDouble((host) => ({
			request: async (payload) =>
				host.request((payload as { value: unknown }).value),
		}));
		const owner = createSharedWorkerOwner({
			createWorker: () => worker,
			handleHostRequest: async (payload) =>
				payload === "bad-response" ? () => undefined : payload,
		});

		await expect(
			owner.request({ value: () => undefined }),
		).rejects.toMatchObject({ code: "invalid-input" });
		await expect(
			owner.request({ value: "bad-response" }),
		).rejects.toMatchObject({ code: "invalid-input" });
		expect(
			await owner.request<Uint8Array>({ value: new Uint8Array([3, 4]) }),
		).toEqual(new Uint8Array([3, 4]));
	});

	test("unknown and late host responses are ignored", async () => {
		const worker = new WorkerDouble((host) => ({
			request: async () => host.request("known"),
		}));
		const owner = createSharedWorkerOwner({
			createWorker: () => worker,
			handleHostRequest: async () => "answer",
		});

		worker.emitToWorker({
			type: "host-response",
			id: 99,
			ok: true,
			value: "late",
		});
		expect(await owner.request<string>({})).toBe("answer");
		worker.emitToWorker({
			type: "host-response",
			id: 0,
			ok: true,
			value: "later",
		});
		expect(await owner.request<string>({})).toBe("answer");
	});

	test("a malformed close envelope never closes worker services", async () => {
		let listener!: (event: { data: unknown }) => void;
		let closeCalls = 0;
		const replies: unknown[] = [];
		serveWorker(
			{
				addEventListener: (_type, nextListener) => {
					listener = nextListener;
				},
				postMessage: (message) => replies.push(message),
			},
			{
				request: async () => undefined,
				close: async () => {
					closeCalls += 1;
				},
			},
		);
		const accessor = { type: "close", id: 0 };
		Object.defineProperty(accessor, "type", {
			get: () => "close",
			enumerable: true,
		});
		for (const data of [{ type: "close", id: 0, extra: true }, accessor]) {
			listener({ data });
		}
		await flush();
		expect(closeCalls).toBe(0);
		expect(replies).toEqual([]);
	});
});

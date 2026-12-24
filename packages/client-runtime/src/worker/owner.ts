import {
	copyWorkerValue,
	isWorkerReply,
	type WorkerChannelName,
	type WorkerReply,
	type WorkerRequest,
	WorkerRpcError,
} from "./wire";

export { copyWorkerValue, WorkerRpcError } from "./wire";

export interface SharedWorkerHandle {
	postMessage(message: unknown): void;
	terminate(): void;
	onmessage: ((event: MessageEvent) => void) | null;
	onmessageerror: ((event: MessageEvent) => void) | null;
	onerror: ((event: ErrorEvent) => void) | null;
}

export interface WorkerRpcChannel {
	request<T = unknown>(
		payload: unknown,
		options?: { signal?: AbortSignal },
	): Promise<T>;
	/** `onFailure` is called once when the Worker is lost. */
	subscribe(
		listener: (value: unknown) => void,
		onFailure?: (error: WorkerRpcError) => void,
	): () => void;
}

export interface SharedWorkerOwner {
	channel(name: WorkerChannelName): WorkerRpcChannel;
	close(): Promise<void>;
}

export interface SharedWorkerOwnerDeps {
	createWorker: () => SharedWorkerHandle;
	/** Answers what only the page can do. */
	handleHostRequest?: (payload: unknown) => Promise<unknown>;
}

interface Subscription {
	channel: WorkerChannelName;
	notify: (value: unknown) => void;
	onFailure?: (error: WorkerRpcError) => void;
}

interface PendingRequest {
	resolve: (value: unknown) => void;
	reject: (error: unknown) => void;
	detachAbort: () => void;
}

/** Owns the one Worker of a page, which starts with the first request. */
export function createSharedWorkerOwner(
	deps: SharedWorkerOwnerDeps,
): SharedWorkerOwner {
	let worker: SharedWorkerHandle | undefined;
	/** The Worker is lost. Nothing brings it back. */
	let failure: WorkerRpcError | undefined;
	let closing: Promise<void> | undefined;
	let settleClose = (_error?: WorkerRpcError) => {};
	let nextId = 0;
	const pending = new Map<number, PendingRequest>();
	const subscriptions = new Set<Subscription>();

	function terminate(): void {
		if (worker === undefined) return;
		worker.onmessage = null;
		worker.onmessageerror = null;
		worker.onerror = null;
		worker.terminate();
		worker = undefined;
	}

	function rejectPending(error: WorkerRpcError): void {
		for (const request of pending.values()) {
			request.detachAbort();
			request.reject(error);
		}
		pending.clear();
	}

	function fail(error: WorkerRpcError): void {
		if (failure !== undefined) return;
		failure = error;
		terminate();
		rejectPending(error);
		settleClose(error);
		const lost = [...subscriptions];
		subscriptions.clear();
		for (const { onFailure } of lost) {
			try {
				onFailure?.(error);
			} catch {
				// One listener that throws must not keep the others from hearing of it.
			}
		}
	}

	async function answerHostRequest(
		target: SharedWorkerHandle,
		{ id, payload }: Extract<WorkerReply, { type: "host-request" }>,
	): Promise<void> {
		let answer: WorkerRequest;
		try {
			if (deps.handleHostRequest === undefined)
				throw new WorkerRpcError("closed", "This page answers no requests.");
			const value = await deps.handleHostRequest(copyWorkerValue(payload));
			answer = {
				type: "host-response",
				id,
				ok: true,
				value: copyWorkerValue(value),
			};
		} catch (error) {
			answer = {
				type: "host-response",
				id,
				ok: false,
				...described(error, "The host request failed."),
			};
		}
		if (worker !== target) return;
		try {
			target.postMessage(answer);
		} catch (error) {
			fail(backendFailure(error, "Could not post the host response."));
		}
	}

	function receive(target: SharedWorkerHandle, reply: WorkerReply): void {
		if (reply.type === "host-request") {
			void answerHostRequest(target, reply);
			return;
		}
		if (reply.type === "close-ack") {
			if (closing === undefined) return;
			terminate();
			settleClose(
				reply.ok ? undefined : new WorkerRpcError(reply.code, reply.message),
			);
			return;
		}
		let value: unknown;
		try {
			if (reply.type === "notification" || reply.ok)
				value = copyWorkerValue(reply.value);
		} catch {
			return;
		}
		if (reply.type === "notification") {
			for (const { channel, notify } of subscriptions)
				if (channel === reply.channel) notify(value);
			return;
		}
		const request = pending.get(reply.id);
		if (request === undefined) return;
		pending.delete(reply.id);
		request.detachAbort();
		if (reply.ok) request.resolve(value);
		else request.reject(new WorkerRpcError(reply.code, reply.message));
	}

	function start(): SharedWorkerHandle {
		if (worker !== undefined) return worker;
		const started = deps.createWorker();
		worker = started;
		started.onmessage = ({ data }) => {
			if (isWorkerReply(data)) receive(started, data);
		};
		started.onerror = ({ message }) =>
			fail(
				new WorkerRpcError(
					"backend-failure",
					message || "The shared worker failed.",
				),
			);
		started.onmessageerror = () =>
			fail(
				new WorkerRpcError(
					"backend-failure",
					"The shared worker message could not be deserialized.",
				),
			);
		return started;
	}

	async function request<T>(
		channel: WorkerChannelName,
		payload: unknown,
		signal: AbortSignal | undefined,
	): Promise<T> {
		if (failure !== undefined) throw failure;
		if (closing !== undefined)
			throw new WorkerRpcError("closed", "The shared worker is closed.");
		const cancelled = () =>
			new WorkerRpcError("cancelled", "The worker request was cancelled.");
		if (signal?.aborted) throw cancelled();
		const wirePayload = copyWorkerValue(payload);
		const target = start();
		const id = nextId++;
		return new Promise<unknown>((resolve, reject) => {
			const abort = () => {
				if (!pending.delete(id)) return;
				try {
					target.postMessage({
						type: "cancel",
						channel,
						id,
					} satisfies WorkerRequest);
				} catch {
					// Nobody waits for it any more.
				}
				reject(cancelled());
			};
			const detachAbort = () => signal?.removeEventListener("abort", abort);
			signal?.addEventListener("abort", abort, { once: true });
			pending.set(id, { resolve, reject, detachAbort });
			try {
				target.postMessage({
					type: "request",
					channel,
					id,
					payload: wirePayload,
				} satisfies WorkerRequest);
			} catch (error) {
				pending.delete(id);
				detachAbort();
				reject(backendFailure(error, "Could not post the worker request."));
			}
		}) as Promise<T>;
	}

	return {
		channel(channel) {
			return {
				subscribe(notify, onFailure) {
					if (failure !== undefined) {
						onFailure?.(failure);
						return () => {};
					}
					const subscription = { channel, notify, onFailure };
					subscriptions.add(subscription);
					return () => void subscriptions.delete(subscription);
				},
				request: (payload, options) =>
					request(channel, payload, options?.signal),
			};
		},
		close() {
			if (closing !== undefined) return closing;
			if (failure !== undefined) return Promise.reject(failure);
			if (worker === undefined) {
				closing = Promise.resolve();
				return closing;
			}
			rejectPending(
				new WorkerRpcError("closed", "The shared worker is closing."),
			);
			closing = new Promise((resolve, reject) => {
				settleClose = (error) => (error ? reject(error) : resolve());
			});
			try {
				worker.postMessage({
					type: "close",
					id: nextId++,
				} satisfies WorkerRequest);
			} catch (error) {
				fail(backendFailure(error, "Could not post the worker close request."));
			}
			return closing;
		},
	};
}

function described(
	error: unknown,
	fallback: string,
): { code: string; message: string } {
	const { code, message } = Object(error) as Record<string, unknown>;
	return {
		code: typeof code === "string" ? code : "backend-failure",
		message:
			typeof message === "string" && message.length > 0 ? message : fallback,
	};
}

function backendFailure(error: unknown, fallback: string): WorkerRpcError {
	return new WorkerRpcError(
		"backend-failure",
		described(error, fallback).message,
	);
}

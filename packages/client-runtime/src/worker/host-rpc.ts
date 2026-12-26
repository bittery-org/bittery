import {
	copyWorkerValue,
	isWorkerRequest,
	type WorkerReply,
	WorkerRpcError,
} from "./wire";

export interface WorkerHostRpcScope {
	addEventListener(
		type: "message",
		listener: (event: { data: unknown }) => void,
	): void;
	postMessage(message: unknown): void;
}

export interface WorkerHostRpc {
	request<T = unknown>(payload: unknown): Promise<T>;
}

interface PendingHostRequest {
	resolve(value: unknown): void;
	reject(error: unknown): void;
}

/**
 * The Worker-side half of the generic reverse RPC. Host behavior is injected by the
 * owner; this transport knows only clone-safe payloads, correlation, and lifetime.
 */
export function createWorkerHostRpc(scope: WorkerHostRpcScope): WorkerHostRpc {
	let nextId = 0;
	const pending = new Map<number, PendingHostRequest>();

	scope.addEventListener("message", (event) => {
		if (!isWorkerRequest(event.data)) return;
		const message = event.data;
		if (message.type !== "host-response") return;
		const request = pending.get(message.id);
		if (request === undefined) return;
		pending.delete(message.id);
		if (!message.ok) {
			request.reject(new WorkerRpcError(message.code, message.message));
			return;
		}
		try {
			request.resolve(copyWorkerValue(message.value));
		} catch (error) {
			request.reject(error);
		}
	});

	return {
		request<T = unknown>(payload: unknown): Promise<T> {
			const id = nextId++;
			const answer = new Promise<unknown>((resolve, reject) => {
				pending.set(id, { resolve, reject });
			});
			try {
				scope.postMessage({
					type: "host-request",
					id,
					payload: copyWorkerValue(payload),
				} satisfies WorkerReply);
			} catch (error) {
				pending.delete(id);
				if (error instanceof WorkerRpcError) return Promise.reject(error);
				const message =
					error instanceof Error && error.message.length > 0
						? error.message
						: "Could not post the host request.";
				return Promise.reject(new WorkerRpcError("backend-failure", message));
			}
			return answer as Promise<T>;
		},
	};
}

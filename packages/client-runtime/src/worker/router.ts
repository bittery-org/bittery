import { copyWorkerValue, isWorkerRequest, type WorkerReply } from "./wire";

export interface WorkerRouterScope {
	addEventListener(
		type: "message",
		listener: (event: { data: unknown }) => void,
	): void;
	postMessage(message: unknown): void;
}

export interface WorkerService {
	request(
		payload: unknown,
		signal: AbortSignal,
		notify: (value: unknown) => void,
	): Promise<unknown>;
	close?(): Promise<void>;
}

export function serveWorker(
	scope: WorkerRouterScope,
	service: WorkerService,
): void {
	const active = new Map<number, AbortController>();
	let closeTask: Promise<void> | null = null;
	scope.addEventListener("message", (event) => {
		if (!isWorkerRequest(event.data)) return;
		const message = event.data;
		if (message.type === "close") {
			for (const controller of active.values()) controller.abort();
			active.clear();
			closeTask ??= Promise.resolve(service.close?.());
			void closeTask.then(
				() =>
					scope.postMessage({
						type: "close-ack",
						id: message.id,
						ok: true,
					} satisfies WorkerReply),
				(error: unknown) => {
					const record = error as { code?: unknown; message?: unknown };
					scope.postMessage({
						type: "close-ack",
						id: message.id,
						ok: false,
						code:
							typeof record.code === "string" ? record.code : "backend-failure",
						message:
							typeof record.message === "string"
								? record.message
								: "The worker failed to close.",
					} satisfies WorkerReply);
				},
			);
			return;
		}
		if (message.type === "cancel") {
			active.get(message.id)?.abort();
			active.delete(message.id);
			return;
		}
		if (message.type !== "request") return;
		const { id, payload } = message;
		const controller = new AbortController();
		active.set(id, controller);
		void Promise.resolve()
			.then(() =>
				service.request(copyWorkerValue(payload), controller.signal, (value) =>
					scope.postMessage({
						type: "notification",
						value: copyWorkerValue(value),
					} satisfies WorkerReply),
				),
			)
			.then((value) => {
				active.delete(id);
				scope.postMessage({
					type: "response",
					id,
					ok: true,
					value: copyWorkerValue(value),
				} satisfies WorkerReply);
			})
			.catch((error: unknown) => {
				active.delete(id);
				const record = error as { code?: unknown; message?: unknown };
				scope.postMessage({
					type: "response",
					id,
					ok: false,
					code:
						typeof record.code === "string" ? record.code : "backend-failure",
					message:
						typeof record.message === "string"
							? record.message
							: "The worker request failed.",
				} satisfies WorkerReply);
			});
	});
}

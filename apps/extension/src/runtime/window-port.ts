/**
 * The popup uses the shared UI client. This Port ends in the offscreen UI adapter, which
 * translates supported interactions into specific Desktop actions. When the window closes, the browser ends the Port, and with it everything it waited for.
 */

import {
	type RuntimeTransport,
	transportErrorCode,
} from "@bittery/client-runtime/client";

export const WINDOW_PORT = "bittery:window";

type Question =
	| { type: "request"; id: string; json: string }
	| { type: "observe"; id: string; json: string }
	/** Ends a request or an observation. */
	| { type: "end"; id: string };

type Answer =
	| { type: "done"; id: string; json?: string }
	| { type: "failed"; id: string; code: string }
	| { type: "projection"; id: string; json: string };

type Port = Pick<
	chrome.runtime.Port,
	"postMessage" | "disconnect" | "onMessage" | "onDisconnect"
>;

/** The offscreen end of a single popup session. */
export function serveWindow(port: Port, runtime: RuntimeTransport): void {
	// Every window counts from one, and the Runtime knows all of them.
	const window = crypto.randomUUID();
	const waiting = new Map<string, AbortController>();
	const observed = new Set<string>();
	let isOpen = true;
	const answer = (message: Answer) => {
		if (isOpen) port.postMessage(message);
	};

	async function ask(question: Exclude<Question, { type: "end" }>) {
		const { id, json } = question;
		const controller = new AbortController();
		const { signal } = controller;
		waiting.set(id, controller);
		try {
			if (question.type === "request") {
				const response = await runtime.request(`${window}:${id}`, json, {
					signal,
				});
				return answer({ type: "done", id, json: response.json });
			}
			observed.add(id);
			await runtime.observe(
				`${window}:${id}`,
				json,
				(projection) => answer({ type: "projection", id, json: projection }),
				{ signal },
			);
			answer({ type: "done", id });
		} catch (error) {
			observed.delete(id);
			answer({ type: "failed", id, code: transportErrorCode(error) });
		} finally {
			waiting.delete(id);
		}
	}

	function end(id: string) {
		waiting.get(id)?.abort();
		if (observed.delete(id))
			void runtime.unobserve(`${window}:${id}`).catch(() => {});
	}

	port.onMessage.addListener((question: Question) => {
		if (question.type === "end") end(question.id);
		else void ask(question);
	});
	port.onDisconnect.addListener(() => {
		isOpen = false;
		for (const id of new Set([...waiting.keys(), ...observed])) end(id);
	});
}

/** `onLost` is called when the Runtime is gone. A new one is locked, so the window starts again. */
export function createWindowTransport(
	connect: () => Promise<Port>,
	onLost: () => void,
): RuntimeTransport {
	interface Waiting {
		resolve(json: string | undefined): void;
		reject(error: unknown): void;
	}
	interface Observer {
		show(projection: string): void;
		fail?: (error: unknown) => void;
	}
	const waiting = new Map<string, Waiting>();
	const observers = new Map<string, Observer>();
	let connecting: Promise<Port> | undefined;
	let isClosed = false;

	function close(): void {
		isClosed = true;
		const error = failure("closed");
		for (const { reject } of waiting.values()) reject(error);
		for (const { fail } of observers.values()) fail?.(error);
		waiting.clear();
		observers.clear();
	}

	async function open(): Promise<Port> {
		const port = await connect();
		port.onMessage.addListener((answer: Answer) => {
			const { id } = answer;
			if (answer.type === "projection")
				return observers.get(id)?.show(answer.json);
			if (answer.type === "done") waiting.get(id)?.resolve(answer.json);
			else waiting.get(id)?.reject(failure(answer.code));
			waiting.delete(id);
		});
		port.onDisconnect.addListener(() => {
			if (isClosed) return;
			close();
			onLost();
		});
		return port;
	}

	async function send(question: Question): Promise<void> {
		if (isClosed) throw failure("closed");
		connecting ??= open();
		(await connecting).postMessage(question);
	}

	function ask(
		question: Exclude<Question, { type: "end" }>,
		signal: AbortSignal | undefined,
	): Promise<string | undefined> {
		const { id } = question;
		return new Promise<string | undefined>((resolve, reject) => {
			const abort = () => {
				waiting.delete(id);
				void send({ type: "end", id }).catch(() => {});
				reject(failure("cancelled"));
			};
			if (signal?.aborted) return reject(failure("cancelled"));
			signal?.addEventListener("abort", abort, { once: true });
			const settled = () => signal?.removeEventListener("abort", abort);
			waiting.set(id, {
				resolve: (json) => {
					settled();
					resolve(json);
				},
				reject: (error) => {
					settled();
					reject(error);
				},
			});
			send(question).catch((error) => {
				waiting.delete(id);
				settled();
				reject(error);
			});
		});
	}

	return {
		async request(id, json, options) {
			if (options?.file !== undefined)
				throw new Error("A Port carries no files.");
			const answer = await ask({ type: "request", id, json }, options?.signal);
			return { json: answer ?? "" };
		},
		async observe(id, json, show, options) {
			observers.set(id, { show, fail: options?.onError });
			try {
				await ask({ type: "observe", id, json }, options?.signal);
			} catch (error) {
				observers.delete(id);
				throw error;
			}
		},
		async unobserve(id) {
			observers.delete(id);
			await send({ type: "end", id });
		},
		async close() {
			if (isClosed) return;
			close();
			(await connecting)?.disconnect();
		},
	};
}

function failure(code: string): Error {
	return Object.assign(new Error(`The Runtime did not answer: ${code}`), {
		code,
	});
}

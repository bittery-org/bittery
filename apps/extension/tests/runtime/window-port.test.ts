import { expect, test } from "bun:test";
import { createFakeRuntimeTransport } from "@bittery/client-runtime/testing";
import {
	createWindowTransport,
	serveWindow,
} from "../../src/runtime/window-port";

/** Two ends that copy what they carry, as the browser does. */
function connectedPorts() {
	const end = () => ({
		messages: [] as ((message: unknown) => void)[],
		closed: [] as (() => void)[],
	});
	const [here, there] = [end(), end()];
	const port = (own: typeof here, other: typeof here) =>
		({
			postMessage: (message: unknown) => {
				const copy = JSON.parse(JSON.stringify(message));
				queueMicrotask(() => {
					for (const listen of other.messages) listen(copy);
				});
			},
			// Only the other end hears of it.
			disconnect: () => {
				for (const listen of other.closed) listen();
			},
			onMessage: { addListener: (it: never) => own.messages.push(it) },
			onDisconnect: { addListener: (it: never) => own.closed.push(it) },
		}) as unknown as chrome.runtime.Port;
	return [port(here, there), port(there, here)] as const;
}

const settle = () => new Promise((resolve) => setTimeout(resolve, 0));

function setUp() {
	const runtime = createFakeRuntimeTransport();
	const [inWindow, inDocument] = connectedPorts();
	serveWindow(inDocument, runtime);
	let lost = 0;
	const transport = createWindowTransport(
		async () => inWindow,
		() => {
			lost += 1;
		},
	);
	return { runtime, inWindow, inDocument, transport, lost: () => lost };
}

const STATUS = JSON.stringify({ type: "runtimeStatus", accountId: null });
const RECHECK = JSON.stringify({ type: "recheckDevice" });

test("answers and projections reach the window that asked", async () => {
	const { runtime, transport } = setUp();
	const seen: string[] = [];
	await transport.observe("observation-1", STATUS, (json) => seen.push(json));
	const projection = { type: "runtimeStatus", value: { accounts: [] } };
	runtime.publish(projection as never);
	runtime.answer({ type: "ok" } as never);
	const answer = await transport.request("1", RECHECK);
	expect(JSON.parse(answer.json)).toEqual({ type: "ok" } as never);
	expect(seen.map((json) => JSON.parse(json))).toEqual([projection] as never);

	await transport.unobserve("observation-1");
	await settle();
	expect(runtime.openObservations()).toEqual([]);
});

test("a window that closes ends what it waited for", async () => {
	const { runtime, inWindow, transport } = setUp();
	const signals: (AbortSignal | undefined)[] = [];
	const request = runtime.request.bind(runtime);
	runtime.request = (id, json, options) => {
		signals.push(options?.signal);
		return request(id, json, options);
	};
	await transport.observe("observation-1", STATUS, () => {});
	void transport.request("1", RECHECK).catch(() => {});
	await settle();
	inWindow.disconnect();
	await settle();
	expect(signals.map((signal) => signal?.aborted)).toEqual([true]);
	expect(runtime.openObservations()).toEqual([]);
});

test("two windows with the same ids do not meet", async () => {
	const { runtime, transport } = setUp();
	const [inWindow, inDocument] = connectedPorts();
	serveWindow(inDocument, runtime);
	const second = createWindowTransport(
		async () => inWindow,
		() => {},
	);
	await transport.observe("observation-1", STATUS, () => {});
	await second.observe("observation-1", STATUS, () => {});
	expect(runtime.openObservations()).toHaveLength(2);
	await second.unobserve("observation-1");
	await settle();
	expect(runtime.openObservations()).toHaveLength(1);
});

test("a lost Runtime fails what waits, and says so once", async () => {
	const { inDocument, transport, lost } = setUp();
	const failed: unknown[] = [];
	await transport.observe("observation-1", STATUS, () => {}, {
		onError: (error) => failed.push(error),
	});
	const waiting = transport.request("1", RECHECK);
	await settle();
	inDocument.disconnect();
	expect(waiting).rejects.toMatchObject({ code: "closed" });
	expect(transport.request("2", RECHECK)).rejects.toMatchObject({
		code: "closed",
	});
	expect(failed).toHaveLength(1);
	expect(lost()).toBe(1);
});

test("giving up reaches the Runtime", async () => {
	const { runtime, transport } = setUp();
	let signal: AbortSignal | undefined;
	const request = runtime.request.bind(runtime);
	runtime.request = (id, json, options) => {
		signal = options?.signal;
		return request(id, json, options);
	};
	const controller = new AbortController();
	const waiting = transport.request("1", RECHECK, {
		signal: controller.signal,
	});
	await settle();
	controller.abort();
	expect(waiting).rejects.toMatchObject({ code: "cancelled" });
	await settle();
	expect(signal?.aborted).toBe(true);
});

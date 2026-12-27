import { expect, test } from "bun:test";
import type { createAppLink, State } from "../../src/runtime/app-link";
import {
	connectPanel,
	type PanelReply,
	type PanelRequest,
} from "../../src/runtime/panel-worker";
import { until } from "../until";

test("navigation cancels a pending save in Desktop before acceptance, even on a same-origin reload", async () => {
	const page = {
		tabId: 8,
		frameId: 0,
		documentId: "first",
		url: "https://shop.example/account",
		documentLifecycle: "active",
	};
	type Listener = (page: { tabId: number; frameId: number }) => void;
	const changes = new Set<Listener>();
	const event = {
		addListener: (cb: Listener) => changes.add(cb),
		removeListener: (cb: Listener) => changes.delete(cb),
	};
	const empty = { addListener: () => {}, removeListener: () => {} };
	Object.assign(globalThis, {
		chrome: {
			tabs: {
				query: async () => [{ id: page.tabId, url: page.url }],
				onRemoved: empty,
				onActivated: empty,
			},
			webNavigation: {
				getFrame: async () => page,
				onBeforeNavigate: event,
				onHistoryStateUpdated: empty,
				onReferenceFragmentUpdated: empty,
			},
		},
	});
	let receive = (_q: PanelRequest) => {};
	let close = () => {};
	const sent: PanelReply[] = [];
	const port = {
		onMessage: {
			addListener: (cb: typeof receive) => {
				receive = cb;
			},
		},
		onDisconnect: {
			addListener: (cb: typeof close) => {
				close = cb;
			},
		},
		postMessage: (answer: PanelReply) => sent.push(answer),
	} as unknown as chrome.runtime.Port;
	const state: State = {
		type: "state",
		epoch: "one",
		approved: true,
		accounts: [{ accountId: "home", label: "Home" }],
		colors: "system",
		biometrics: false,
	};
	let confirmation: AbortSignal | undefined;
	let resume = () => {};
	const waiting = new Promise<void>((resolve) => {
		resume = resolve;
	});
	const app = {
		state,
		act: async (
			...args: Parameters<ReturnType<typeof createAppLink>["act"]>
		) => {
			confirmation = args[4];
			await waiting;
			return {
				type: "accepted",
				itemId: "new",
				operationId: "one",
				replicaRevision: "2",
			};
		},
	} as unknown as ReturnType<typeof createAppLink>;
	connectPanel(port, app, new Set());
	receive({
		tabId: 8,
		origin: "https://shop.example",
		documentId: "first",
		url: page.url,
		id: "save",
		epoch: "one",
		accountId: "home",
		action: {
			type: "createLogin",
			automatic: false,
			vaultId: "home",
			data: { title: "Shop" },
		},
	});
	const signal = await until(() => confirmation);
	for (const changed of changes) changed(page);
	resume();
	expect(signal.aborted).toBe(true);
	await until(() => sent.length === 2);
	expect(sent[1]).toMatchObject({
		type: "answer",
		answer: { type: "refused" },
	});
	close();
	expect(changes.size).toBe(0);
});

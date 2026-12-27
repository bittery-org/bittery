import type {
	BrowserAction,
	BrowserAnswer,
	BrowserPage,
} from "@bittery/client-runtime/protocol";
import type { createAppLink, State } from "./app-link";
import { challenge } from "./ask-server";
import { activePage, samePage } from "./page";

/** Only the Extension's offscreen UI can send these. A site never gets this port. */
export type PanelRequest = {
	id: string;
	epoch: string;
	accountId: string;
	action: BrowserAction;
	origin?: string;
	tabId?: number;
	documentId?: string;
	url?: string;
};
export type PanelReply =
	| { type: "state"; state: State | null }
	| { type: "answer"; id: string; answer: BrowserAnswer };

export function connectPanel(
	port: chrome.runtime.Port,
	app: ReturnType<typeof createAppLink>,
	panels: Set<() => void>,
) {
	let scope: State | undefined;
	const ongoing = new Map<string, AbortController>();
	const cancel = () => {
		for (const pending of ongoing.values()) pending.abort();
		ongoing.clear();
	};
	const update = () => {
		if (scope === app.state) return;
		cancel();
		scope = app.state;
		port.postMessage({
			type: "state",
			state: scope ?? null,
		} satisfies PanelReply);
	};
	panels.add(update);
	update();
	port.onDisconnect.addListener(() => {
		panels.delete(update);
		cancel();
	});
	port.onMessage.addListener(
		async (message: PanelRequest | { cancel: string }) => {
			if ("cancel" in message) {
				ongoing.get(message.cancel)?.abort();
				return;
			}
			const { epoch, id, accountId, action } = message;
			const controller = new AbortController();
			ongoing.set(id, controller);
			const state = scope;
			let answer: BrowserAnswer = { type: "refused" };
			try {
				if (state && state.epoch === epoch)
					answer = await act(state, message, controller.signal, (page) =>
						app.act(state, page, accountId, action, controller.signal),
					);
			} catch {
				/* A closed or replaced tab refuses the action. */
			}
			if (!ongoing.delete(id)) return;
			if (scope !== state || controller.signal.aborted)
				answer = { type: "refused" };
			port.postMessage({ type: "answer", id, answer } satisfies PanelReply);
		},
	);
}

async function act(
	state: State,
	where: PanelRequest,
	signal: AbortSignal,
	perform: (page: BrowserPage) => Promise<BrowserAnswer>,
): Promise<BrowserAnswer> {
	const denied: BrowserAnswer = { type: "refused" };
	const { origin, action, tabId, documentId, url } = where;
	if (action.type === "findServerLogins" || action.type === "useServerLogin") {
		const [tab] = await chrome.tabs.query({
			active: true,
			lastFocusedWindow: true,
		});
		if (!origin || tab?.id === undefined) return denied;
		const request = challenge(tab.id, origin);
		if (!request || signal.aborted) return denied;
		const result = await perform({
			tabId: tab.id,
			frameId: 0,
			documentId: request.requestId,
			origin,
		});
		const now = await chrome.tabs.get(tab.id);
		return now.active &&
			challenge(tab.id, origin)?.requestId === request.requestId
			? result
			: denied;
	}
	const source = await activePage().catch(() => undefined);
	if (signal.aborted) return denied;
	if (!source) {
		if (origin || tabId !== undefined) return denied;
		// A toolbar over a browser settings page can still search or generate a password.
		return perform({
			tabId: 0,
			frameId: 0,
			origin: "",
			documentId: state.epoch,
		});
	}
	if (
		(origin && origin !== source.page.origin) ||
		(tabId !== undefined && tabId !== source.page.tabId) ||
		(documentId && documentId !== source.page.documentId) ||
		(url && url !== source.url)
	)
		return denied;
	if (action.type === "fillFields" || action.type === "continueFill") {
		if (action.place !== null)
			action.place = `${state.epoch}:${source.page.tabId}`;
	}
	const result = await perform(source.page);
	return samePage(source, await activePage()) ? result : denied;
}

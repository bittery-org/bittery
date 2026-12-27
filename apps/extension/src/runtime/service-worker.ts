import { createAppLink } from "./app-link";
import { activePage, isPopup, type Target } from "./page";
import { connectPanel } from "./panel-worker";
import { createPrompts } from "./prompts";
import type { Choice, Screen, View } from "./window-messages";

const panels = new Set<() => void>();
const windows = new Set<() => void>();
const storage = chrome.storage.local;
const privateStore = storage.setAccessLevel({
	accessLevel: "TRUSTED_CONTEXTS",
});
const app = createAppLink(
	() => {
		const port = chrome.runtime.connectNative("com.bittery.desktop");
		port.onDisconnect.addListener(() => {
			void chrome.runtime.lastError;
		});
		return port;
	},
	{
		async read() {
			await privateStore;
			const { profile } = await storage.get("profile");
			return typeof profile === "string" ? profile : null;
		},
		async keep(profile) {
			await privateStore;
			await storage.set({ profile });
		},
	},
	(contactOnly) => {
		if (contactOnly) {
			for (const notify of panels) notify();
			return;
		}
		prompts.cancel();
		for (const notify of panels) notify();
		for (const redraw of windows) redraw();
	},
);

const prompts = createPrompts(app, () => windows.size > 0);
chrome.runtime.onStartup.addListener(() => app.start());

chrome.runtime.onInstalled.addListener(() => app.start());
app.start();

function showPopup(port: chrome.runtime.Port) {
	const prompt = prompts.take();
	let controller = new AbortController();
	let version = "";
	let choose: ((choice: Choice) => void) | undefined;
	let target: Target | undefined;
	function show(view: View, act?: typeof choose) {
		version = crypto.randomUUID();
		choose = act;
		port.postMessage({
			view,
			version,
			colors: app.state?.colors ?? "system",
		} satisfies Screen);
	}
	const invalidate = () => {
		controller.abort();
		target = undefined;
		show({ type: "changed" });
	};
	const moved = ({ tabId, frameId }: { tabId: number; frameId: number }) => {
		if (target?.page.tabId === tabId && frameId === 0) invalidate();
	};
	const switched = () => {
		if (target) invalidate();
	};
	const navigation = [
		chrome.webNavigation.onBeforeNavigate,
		chrome.webNavigation.onHistoryStateUpdated,
		chrome.webNavigation.onReferenceFragmentUpdated,
	];
	for (const event of navigation) event.addListener(moved);
	chrome.tabs.onActivated.addListener(switched);
	const refresh = async () => {
		controller.abort();
		controller = new AbortController();
		target = undefined;
		const { signal } = controller;
		const state = app.state;
		if (prompt) {
			if (prompt.signal.aborted || !state) return show({ type: "close" });
			return show(prompt.view, (choice) => {
				show({ type: "busy" });
				void prompt.choose(choice);
			});
		}
		if (!state)
			return show({ type: "missing" }, (choice) => {
				if (choice.type === "retry") app.retry();
			});
		if (!state.approved)
			return show({ type: "connect", asking: app.connecting }, (choice) => {
				if (choice.type === "connect") app.connect();
			});
		if (!state.accounts.length)
			return show({ type: "locked" }, (choice) => {
				if (choice.type === "unlock") app.unlock();
			});
		target = await activePage().catch(() => undefined);
		if (signal.aborted || app.state !== state) return;
		show(
			{ type: "ready", epoch: state.epoch, asking: app.connecting },
			(choice) => {
				if (choice.type === "open") app.show();
				if (choice.type === "connect") app.connect();
			},
		);
	};
	const close = () => show({ type: "close" });
	prompt?.signal.addEventListener("abort", close);
	windows.add(refresh);
	port.onDisconnect.addListener(() => {
		windows.delete(refresh);
		prompt?.signal.removeEventListener("abort", close);
		prompt?.closed();
		controller.abort();
		for (const event of navigation) event.removeListener(moved);
		chrome.tabs.onActivated.removeListener(switched);
	});
	port.onMessage.addListener((choice: Choice) => {
		if (choice.version !== version) return;
		if (choice.type === "lock") app.lock();
		else choose?.(choice);
	});
	app.start();
	void refresh();
}

chrome.runtime.onConnect.addListener((port) => {
	if (
		port.name === "popup" &&
		isPopup(port.sender, chrome.runtime.getURL("popup.html"))
	)
		showPopup(port);
	else if (port.name === "passkey") prompts.passkey(port);
	else if (
		port.name === "desktop-ui" &&
		!port.sender?.tab &&
		port.sender?.url === chrome.runtime.getURL(OFFSCREEN_PAGE)
	)
		connectPanel(port, app, panels);
});

import { answerServers } from "./ask-server";
import { listenToShortcuts } from "./shortcuts";
import {
	type AskTab,
	OFFSCREEN_PAGE,
	type OpenWindow,
	type ShowHint,
	type TabAnswer,
	type TakePicture,
	WAKE,
} from "./wake";

let opening: Promise<void> | undefined;

async function isOpen(): Promise<boolean> {
	const documents = await chrome.runtime.getContexts({
		contextTypes: [chrome.runtime.ContextType.OFFSCREEN_DOCUMENT],
	});
	return documents.length > 0;
}

async function open(): Promise<void> {
	if (await isOpen()) return;
	try {
		await chrome.offscreen.createDocument({
			url: OFFSCREEN_PAGE,
			reasons: [chrome.offscreen.Reason.CLIPBOARD],
			justification: "Clears copied secrets even after the popup has closed.",
		});
	} catch (error) {
		// The service worker before this one may have opened it. Chrome allows only one.
		if (!(await isOpen())) throw error;
	}
}

const wake = () => {
	opening ??= open().finally(() => {
		opening = undefined;
	});
	return opening;
};

/** The small window at the sign of Bittery. A website can neither cover nor move it. */
async function openWindow({ tabId }: OpenWindow): Promise<void> {
	const { active, windowId } = await chrome.tabs.get(tabId);
	if (!active) throw new Error("Nobody looks at this tab.");
	await chrome.action.openPopup({ windowId });
}

async function takePicture({ tabId, origin }: TakePicture): Promise<string> {
	const look = async () => {
		const { active, windowId, url } = await chrome.tabs.get(tabId);
		if (!active || !url || new URL(url).origin !== origin)
			throw new Error("Nobody looks at this page.");
		return windowId;
	};
	const windowId = await look();
	const picture = await chrome.tabs.captureVisibleTab(windowId, {
		format: "png",
	});
	// Somebody may have gone to another tab meanwhile.
	await look();
	return picture;
}

const showHint = ({ tabId, isThere }: ShowHint) =>
	chrome.action.setBadgeText({ tabId, text: isThere ? "!" : "" });

async function askTab({ tabId, question }: AskTab): Promise<TabAnswer> {
	const frame = await chrome.webNavigation.getFrame({ tabId, frameId: 0 });
	if (!frame?.documentId || frame.documentLifecycle !== "active") return null;
	const { url: address, documentId } = frame;
	const answer = await chrome.tabs
		.sendMessage(tabId, question, { documentId })
		.catch(() => null);
	return { address, documentId, answer };
}

/** Passes on what the desktop app and the document of the Runtime say. Keys in it are sealed. */
function workFor(
	message: unknown,
	sender: chrome.runtime.MessageSender,
): Promise<unknown> | undefined {
	if (message === WAKE) return wake();
	const { type } = Object(message) as Partial<
		OpenWindow | AskTab | TakePicture | ShowHint
	>;
	const isFromRuntime =
		!sender.tab && sender.url === chrome.runtime.getURL(OFFSCREEN_PAGE);
	if (type === "bittery:open-window" && isFromRuntime)
		return openWindow(message as OpenWindow);
	if (type === "bittery:take-picture" && isFromRuntime)
		return takePicture(message as TakePicture);
	if (type === "bittery:show-hint" && isFromRuntime)
		return showHint(message as ShowHint);
	if (type === "bittery:ask-tab" && isFromRuntime)
		return askTab(message as AskTab);
}

chrome.runtime.onMessage.addListener((message, sender, answer) => {
	const work = workFor(message, sender);
	work?.then(
		(result) => answer(result === undefined ? true : result),
		() => answer(false),
	);
	return work !== undefined;
});

answerServers(wake, () => app.state?.epoch);
listenToShortcuts(wake, () =>
	app.state?.approved ? app.state.epoch : undefined,
);

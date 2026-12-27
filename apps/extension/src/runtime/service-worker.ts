import type { PageValue } from "@bittery/client-runtime/protocol";
import { createAppLink } from "./app-link";
import { activePage, isPopup, samePage, type Target } from "./page";
import { createPrompts } from "./prompts";
import type { Choice, Login, Screen, View } from "./window-messages";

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
	() => {
		prompts.cancel();
		for (const redraw of windows) redraw();
	},
);

const prompts = createPrompts(app, () => windows.size > 0);
chrome.runtime.onStartup.addListener(() => app.start());

function inPage({ page, url }: Target, message: object) {
	return chrome.tabs.sendMessage(
		page.tabId,
		{ ...message, url },
		{ documentId: page.documentId },
	);
}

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
				if (choice.type === "retry") app.start();
			});
		if (!state.approved)
			return show({ type: "connect", asking: app.connecting }, (choice) => {
				if (choice.type === "connect") app.connect();
			});
		if (!state.accounts.length)
			return show({ type: "locked" }, (choice) => {
				if (choice.type === "unlock") app.unlock();
			});
		const current = async (where: Target) =>
			samePage(where, await activePage()) &&
			!signal.aborted &&
			state === app.state;
		show({ type: "busy" });
		const failed = () => {
			if (!signal.aborted) show({ type: "failed" });
		};
		try {
			const here = await activePage();
			if (signal.aborted) return;
			target = here;
			const logins: Login[] = [];
			if (here)
				for (const { accountId, label } of state.accounts) {
					const result = await app.act(
						state,
						here.page,
						accountId,
						{ type: "matches" },
						signal,
					);
					if (result.type !== "matches") return failed();
					for (const login of result.logins)
						logins.push({ ...login, accountId, label });
				}
			if (here && !(await current(here))) return failed();
			const fill = async (login: Login, where: Target) => {
				if (!(await current(where))) return failed();
				const nonce = crypto.randomUUID();
				const values: unknown = await inPage(where, { type: "fields", nonce });
				const allowed: PageValue[] = ["userName", "password", "oneTimeCode"];
				const wanted = allowed.filter(
					(value) => Array.isArray(values) && values.includes(value),
				);
				if (!wanted.length || !(await current(where))) return failed();
				const { itemId, accountId } = login;
				const result = await app.act(
					state,
					where.page,
					accountId,
					{ type: "fill", itemId, wanted },
					signal,
				);
				if (result.type !== "filled" || !(await current(where)))
					return failed();
				const done = await inPage(where, {
					type: "fill",
					nonce,
					values: result.values,
				});
				if (!signal.aborted) show({ type: done === true ? "close" : "failed" });
			};
			show({ type: "ready", origin: here?.page.origin, logins }, (choice) => {
				if (choice.type !== "fill" || !here) return;
				const login = logins[choice.index];
				if (!login) return;
				show({ type: "busy" });
				void fill(login, here).catch(failed);
			});
		} catch {
			failed();
		}
	};
	const close = () =>
		show({
			type: prompt?.signal.reason === "saveFailed" ? "saveFailed" : "close",
		});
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
	else port.disconnect();
});
chrome.commands.onCommand.addListener((command) => {
	if (command === "fill-in") void chrome.action.openPopup();
});

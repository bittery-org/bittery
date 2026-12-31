import { expect, test } from "bun:test";
import type {
	FromDesktopApp,
	ToDesktopApp,
} from "@bittery/client-runtime/protocol";
import { createAppLink } from "../../src/runtime/app-link";
import { whoAsks } from "../../src/runtime/callers";
import { isPopup, samePage, website } from "../../src/runtime/page";

function native() {
	const heard: ToDesktopApp[] = [];
	let receive = (_msg: FromDesktopApp) => {};
	let close = () => {};
	const port = {
		postMessage: (msg: ToDesktopApp) => heard.push(msg),
		onMessage: {
			addListener: (listener: typeof receive) => {
				receive = listener;
			},
		},
		onDisconnect: {
			addListener: (listener: typeof close) => {
				close = listener;
			},
		},
		disconnect: () => close(),
	} as chrome.runtime.Port;
	return {
		port,
		heard,
		send: (msg: FromDesktopApp) => receive(msg),
		end: () => close(),
	};
}

const page = {
	origin: "https://example.org",
	documentId: "here",
	frameId: 0,
	tabId: 32,
};
test("every page binding counts, including same-origin reloads and history changes", () => {
	const target = { page, url: `${page.origin}/one` };
	expect(samePage(target, target)).toBe(true);
	for (const diff of [
		{ origin: "https://other.example.org" },
		{ documentId: "other" },
		{ tabId: 22 },
		{ frameId: 2 },
	]) {
		expect(samePage(target, { ...target, page: { ...page, ...diff } })).toBe(
			false,
		);
	}
	expect(samePage(target, { page, url: `${page.origin}/two` })).toBe(false);
});

test("a content script or an embedded popup cannot ask to approve, unlock or fill", () => {
	const origin = "chrome-extension://extension";
	const url = `${origin}/popup.html`;
	expect(isPopup({ url, origin }, url)).toBe(true);
	for (const sender of [
		{ origin: page.origin, url: page.origin },
		{ url, origin, frameId: 1 },
		{ url, origin, tab: { id: 5 } as chrome.tabs.Tab },
		{ url, origin: "null" },
	]) {
		expect(isPopup(sender, url)).toBe(false);
	}
});

test("a lost connection, cancellation or a lock ends each outstanding choice", async () => {
	for (const end of ["lost", "cancel", "lock"]) {
		let host = native();
		const link = createAppLink(
			() => host.port,
			{ read: async () => "profile", keep: async () => {} },
			() => {},
		);
		link.start();
		const available = {
			type: "state",
			epoch: "one",
			approved: true,
			accounts: [{ accountId: "account", label: null }],
			colors: "system",
			biometrics: false,
		} as const;
		host.send({
			...available,
			accounts: [{ accountId: "account", label: null }],
		});
		const controller = new AbortController();
		const scope = link.state;
		if (!scope) throw new Error("Missing Desktop state");
		const asking = link.act(
			scope,
			page,
			"account",
			{
				type: "fillFields",
				shownOrigin: page.origin,
				confirmedFor: null,
				place: null,
				guard: { itemId: "login", vaultId: "private", contentId: "current" },
				wanted: ["password"],
			},
			controller.signal,
		);
		const sent = host.heard[0];
		if (sent?.type !== "act") throw new Error("Missing action");
		const old = host;
		if (end === "lost") {
			host.end();
			host = native();
			link.start();
		} else if (end === "cancel") {
			controller.abort();
			expect(host.heard[1]).toEqual({ type: "cancel", id: sent.id });
		} else link.lock();
		host.send({
			...available,
			epoch: "two",
			accounts: [{ accountId: "account", label: null }],
		});
		old.send({
			type: "answer",
			id: sent.id,
			epoch: "one",
			answer: {
				type: "filledIn",
				hasMore: false,
				values: [{ value: "password", text: "old" }],
			},
		});
		expect(await asking).toEqual({ type: "refused" });
		expect(
			await link.act(
				scope,
				page,
				"account",
				{
					type: "browse",
					query: null,
					category: null,
					vaultId: null,
					include: null,
				},
				new AbortController().signal,
			),
		).toEqual({ type: "refused" });
	}
});

test("a content message cannot substitute its own frame, document or origin", () => {
	const url = `${page.origin}/sign-in`;
	const sender = {
		url,
		origin: page.origin,
		documentId: page.documentId,
		documentLifecycle: "active",
		frameId: 0,
		tab: { id: page.tabId, active: true, url } as chrome.tabs.Tab,
	};
	expect(website(sender)?.page).toEqual(page);
	for (const invalid of [
		{ frameId: 1 },
		{ documentId: undefined },
		{ documentLifecycle: "cached" },
		{ origin: "null" },
		{ origin: "https://another.example" },
		{ tab: undefined },
		{ tab: { ...sender.tab, url: undefined } },
		{ tab: { ...sender.tab, url: "https://another.example/sign-in" } },
	]) {
		expect(website({ ...sender, ...invalid })).toBeUndefined();
	}
});

test("a page that went on without loading is where its tab is now", () => {
	const now = { page, url: `${page.origin}/login` };
	const sender = {
		// Chrome keeps the address here that the document was loaded with.
		url: `${page.origin}/`,
		origin: page.origin,
		documentId: page.documentId,
		documentLifecycle: "active",
		frameId: 0,
		tab: { id: page.tabId, active: true, url: now.url } as chrome.tabs.Tab,
	};
	expect(samePage(now, website(sender))).toBe(true);
	expect(whoAsks(sender, "chrome-extension://extension")).toMatchObject({
		kind: "website",
		url: now.url,
	});
});

test("an approved profile can request the additional Accounts shown in Desktop", () => {
	const host = native();
	const app = createAppLink(
		() => host.port,
		{ read: async () => "profile", keep: async () => {} },
		() => {},
	);
	app.start();
	host.send({
		type: "state",
		epoch: "first",
		accounts: [{ accountId: "a", label: "One" }],
		approved: true,
		biometrics: false,
		colors: "system",
	});
	app.connect();
	app.connect();
	expect(host.heard).toEqual([{ type: "connect" }]);
	host.send({
		type: "state",
		epoch: "second",
		accounts: [
			{ accountId: "a", label: "One" },
			{ accountId: "b", label: "Two" },
		],
		approved: true,
		biometrics: false,
		colors: "system",
	});
	expect(app.state?.accounts.map((it) => it.accountId)).toEqual(["a", "b"]);
});

test("Try again starts a fresh handshake when the previous host has not answered", () => {
	const stalled = native();
	const available = native();
	let starts = 0;
	const link = createAppLink(
		() => (++starts === 1 ? stalled : available).port,
		{ read: async () => null, keep: async () => {} },
		() => {},
	);
	link.start();
	link.retry();
	expect(starts).toBe(2);
	const state = {
		type: "state" as const,
		epoch: "current",
		approved: false,
		accounts: [],
		colors: "system" as const,
		biometrics: false,
	};
	available.send(state);
	stalled.send({ ...state, epoch: "stale" });
	expect(link.state?.epoch).toBe("current");
	link.retry();
	expect(starts).toBe(2);
});

test("Desktop contact changes do not replace the connection or cancel a choice", async () => {
	const host = native();
	const app = createAppLink(
		() => host.port,
		{ read: async () => null, keep: async () => {} },
		() => {},
	);
	app.start();
	const initial = {
		type: "state" as const,
		epoch: "current",
		approved: true,
		accounts: [{ accountId: "a", label: "One" }],
		colors: "system" as const,
		biometrics: false,
	};
	host.send(initial);
	const connection = app.state;
	if (!connection) throw new Error("no connection");
	const result = app.act(
		connection,
		page,
		"a",
		{ type: "recordActivity" },
		new AbortController().signal,
	);
	const request = host.heard[0];
	if (request?.type !== "act") throw new Error("no request");
	host.send({
		...initial,
		accounts: [{ accountId: "a", label: "One", offline: { completeAt: null } }],
	});
	expect(app.state).toBe(connection);
	expect(app.state?.accounts[0]?.offline).toEqual({ completeAt: null });
	host.send({
		type: "answer",
		epoch: "current",
		id: request.id,
		answer: { type: "noted" },
	});
	expect(await result).toEqual({ type: "noted" });
});

test("adding another Account stays pending when an Account opens and reports a refusal", () => {
	const host = native();
	const app = createAppLink(
		() => host.port,
		{ read: async () => null, keep: async () => {} },
		() => {},
	);
	app.start();
	const initial = {
		type: "state" as const,
		epoch: "one",
		approved: true,
		accounts: [{ accountId: "a", label: "One" }],
		colors: "system" as const,
		biometrics: false,
	};
	host.send(initial);
	app.connect();
	host.send({ ...initial, epoch: "two" });
	app.connect();
	expect(host.heard).toEqual([{ type: "connect" }]);
	host.send({ type: "declined" });
	expect(app.connecting).toBe("declined");
	app.connect();
	host.send({ type: "approved", profile: "same" });
	host.send({ ...initial, epoch: "three" });
	expect(app.connecting).toBeUndefined();
});

test("an action that is too long for Desktop is refused and does not cost the connection", async () => {
	const host = native();
	const link = createAppLink(
		() => host.port,
		{ read: async () => "profile", keep: async () => {} },
		() => {},
	);
	link.start();
	host.send({
		type: "state",
		epoch: "one",
		approved: true,
		biometrics: false,
		accounts: [{ accountId: "a", label: null, offline: null }],
	} as unknown as FromDesktopApp);
	const scope = link.state;
	if (!scope) throw new Error("the state is here");
	const { signal } = new AbortController();
	const acts = () => host.heard.filter(({ type }) => type === "act").length;
	// Desktop counts bytes, and each of these letters has two.
	const ask = (letters: number) =>
		link.act(
			scope,
			page,
			"a",
			{ type: "makePassword", recipe: "ü".repeat(letters) } as never,
			signal,
		);
	expect(await ask(33_000)).toEqual({ type: "refused" });
	expect(acts()).toBe(0);
	void ask(32_000);
	expect(acts()).toBe(1);
});

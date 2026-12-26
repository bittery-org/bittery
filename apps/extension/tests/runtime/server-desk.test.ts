import { afterEach, expect, setSystemTime, test } from "bun:test";
import type { RuntimeClient } from "@bittery/client-runtime/client";
import { isForPerson } from "../../src/runtime/ask-server";
import type { Card } from "../../src/runtime/save-desk";
import { createServerDesk } from "../../src/runtime/server-desk";
import type {
	FromServerWindow,
	ToBrowser,
	ToServerWindow,
} from "../../src/runtime/server-messages";
import { until } from "../until";

const origin = "https://stage.example";
const asked = {
	type: "asked",
	tabId: 7,
	address: `${origin}/admin?token=secret`,
	realm: "Test system",
};
const settle = () => new Promise((resolve) => setTimeout(resolve, 3));

afterEach(() => {
	setSystemTime();
});
const login = (itemId: string) => ({
	accountId: "a",
	itemId,
	title: `The ${itemId}`,
	userName: `user of ${itemId}`,
	vaultId: "home",
	vaultName: "Private",
	address: origin,
	isExact: true,
	losesEncryption: false,
	canAddAddress: true,
	otherPeople: 0,
});

/** One end of a Port. The test plays the other one. */
function port<Received>() {
	const received: Received[] = [];
	const onMessage: ((message: unknown) => void)[] = [];
	const onDisconnect: (() => void)[] = [];
	const end = { isClosed: false };
	return {
		received,
		end,
		say: async (message: unknown) => {
			for (const listen of onMessage) listen(message);
			await settle();
		},
		leave: async () => {
			for (const listen of onDisconnect) listen();
			await settle();
		},
		port: {
			postMessage: (message: Received) => received.push(message),
			disconnect: () => {
				end.isClosed = true;
			},
			onMessage: { addListener: (it: never) => onMessage.push(it) },
			onDisconnect: { addListener: (it: never) => onDisconnect.push(it) },
		} as unknown as chrome.runtime.Port,
	};
}

function setUp({
	access = "unlocked",
	logins = [login("one")],
	own = undefined as string | undefined,
	opens = true,
	/** As long as in the browser, unless a test waits for it. */
	windowAppearsMs = undefined as number | undefined,
} = {}) {
	const done: unknown[] = [];
	const used: unknown[] = [];
	const told: Card[] = [];
	const note = (name: string) => async (input: unknown) => {
		done.push([name, input]);
		return { itemId: "new" };
	};
	const client = {
		session: () => ({
			subscribe: () => () => {},
			getSnapshot: () => ({
				state: access,
				accounts: [{ accountId: "a", access }],
			}),
		}),
		items: () => ({
			subscribe: () => () => {},
			getSnapshot: () => ({
				state: "ready",
				value: {
					vaults: [
						{
							vaultId: "team",
							name: "Team",
							vaultType: "team",
							role: "member",
							members: [{}, {}],
						},
						{
							vaultId: "home",
							name: "Private",
							vaultType: "personal",
							role: "owner",
							members: [{}],
						},
					],
					items: [],
				},
			}),
		}),
		findServerLogins: async (input: unknown) => {
			expect(input).toEqual({ address: origin, accountId: "a" });
			return {
				logins,
				own: own && { accountId: "a", itemId: own, website: origin },
				place: { accountId: "a", vaultId: "home" },
			};
		},
		useServerLogin: async (input: { itemId: string }) => {
			used.push(input);
			return {
				values: [
					{ value: "userName", text: `user of ${input.itemId}` },
					{ value: "password", text: `password of ${input.itemId}` },
				],
			};
		},
		setServerSignIn: note("byItself"),
		suggestItemValues: async () => ({ title: "Stage" }),
		createItem: note("create"),
		trashItem: note("trash"),
		setLoginPassword: note("password"),
	} as unknown as RuntimeClient;
	const windows: number[] = [];
	const desk = createServerDesk(
		client,
		{
			openWindow: async (tabId) => {
				windows.push(tabId);
				return opens;
			},
			tell: (_tabId, card) => told.push(card),
			noteUse: () => {},
			activeAccount: () => "a",
		},
		{ windowAppearsMs },
	);
	const browser = () => {
		const end = port<ToBrowser>();
		desk.serveBrowser(end.port);
		return end;
	};
	const window = (first: "open" | "look" | null = "open") => {
		const end = port<ToServerWindow>();
		desk.serveWindow(end.port);
		if (first) void end.say({ type: first });
		return {
			...end,
			/** The window closes itself when it hears that it can. */
			answer: async (answer: FromServerWindow) => {
				await end.say(answer);
				if (end.received.at(-1)?.type === "over") await end.leave();
			},
		};
	};
	return { done, used, told, windows, browser, window };
}

const given = (name: string) => ({
	type: "answer",
	credentials: { username: `user of ${name}`, password: `password of ${name}` },
});
const NOTHING = { type: "answer", credentials: null };

test("the server gets the login that somebody chose, and nothing before", async () => {
	const it = setUp({ logins: [login("one"), login("two")] });
	const browser = it.browser();
	await browser.say(asked);
	expect(browser.received).toEqual([]);
	const window = it.window();
	expect(window.received).toMatchObject([
		{
			type: "asked",
			question: {
				type: "choose",
				host: "stage.example",
				realm: "Test system",
				hasEncryption: true,
				logins: [{ itemId: "one" }, { itemId: "two" }],
			},
		},
	]);
	await window.answer({ type: "choose", login: 1, byItself: false });
	expect(browser.received).toEqual([given("two")] as never);
	expect(it.used).toEqual([{ accountId: "a", itemId: "two", address: origin }]);
	expect(window.received.at(-1)).toEqual({ type: "over" });
	await browser.say({ type: "letIn" });
	expect(it.done).toEqual([]);
});

test("whoever is locked, says no or closes the window types it into the browser", async () => {
	const locked = setUp({ access: "locked" });
	const first = locked.browser();
	await first.say(asked);
	expect(first.received).toEqual([NOTHING] as never);
	expect(locked.windows).toEqual([]);

	for (const say of ["browser", "close"]) {
		const it = setUp();
		const browser = it.browser();
		await browser.say(asked);
		const window = it.window();
		if (say === "close") await window.leave();
		else await window.answer({ type: "browser" });
		expect(browser.received).toEqual([NOTHING] as never);
		expect(it.used).toEqual([]);
	}

	// The browser shows no window, or another one already asks something.
	const closed = setUp({ opens: false });
	const other = closed.browser();
	await other.say(asked);
	expect(other.received).toEqual([NOTHING] as never);
	const hidden = setUp({ windowAppearsMs: 30 });
	const late = hidden.browser();
	await late.say(asked);
	const second = hidden.browser();
	await second.say({ ...asked, tabId: 8 });
	expect(second.received).toEqual([NOTHING] as never);
	await until(() => late.received.length);
	expect(late.received).toEqual([NOTHING] as never);
});

test("a refused login goes to the server once, and can be corrected", async () => {
	const it = setUp({ own: "one" });
	const browser = it.browser();
	await browser.say(asked);
	// By itself, without a window.
	expect(browser.received).toEqual([given("one")] as never);
	expect(it.windows).toEqual([]);
	await browser.say(asked);
	expect(browser.received).toHaveLength(1);
	expect(it.done).toEqual([
		["byItself", { accountId: "a", address: origin, itemId: null }],
	]);
	const window = it.window();
	expect(window.received).toMatchObject([
		{ question: { type: "refused", login: { itemId: "one" } } },
	]);
	await window.answer({ type: "correct", password: "right" });
	expect(browser.received.at(-1)).toEqual({
		type: "answer",
		credentials: { username: "user of one", password: "right" },
	});
	// It is changed only once the server has taken it.
	expect(it.done).toHaveLength(1);
	await browser.say({ type: "letIn" });
	expect(it.done.at(-1)).toEqual([
		"password",
		{ accountId: "a", itemId: "one", password: "right" },
	]);
	expect(it.told).toHaveLength(1);
});

test("by itself from now on, but only once it has worked", async () => {
	const it = setUp();
	const browser = it.browser();
	await browser.say(asked);
	await it.window().answer({ type: "choose", login: 0, byItself: true });
	expect(it.done).toEqual([]);
	await browser.say({ type: "letIn" });
	expect(it.done).toEqual([
		["byItself", { accountId: "a", address: origin, itemId: "one" }],
	]);

	const open = setUp();
	const plain = open.browser();
	await plain.say({ ...asked, address: "https://stage.example" });
	await open.window().answer({ type: "choose", login: 0, byItself: true });
	await plain.say(asked);
	// Refused: nobody wanted that by itself.
	await plain.leave();
	expect(open.done).toHaveLength(1);
});

test("a new login is saved only after the server has let the person in", async () => {
	const it = setUp({ logins: [] });
	const browser = it.browser();
	await browser.say(asked);
	const window = it.window();
	expect(window.received).toMatchObject([
		{
			question: {
				type: "new",
				suggested: 0,
				refused: null,
				places: [{ name: "Private" }, { name: "Team", people: 2 }],
			},
		},
	]);
	const wrong = { type: "new", saves: true, place: 1 } as const;
	await window.answer({ ...wrong, username: "agency", password: "wrong" });
	await browser.say(asked);
	const again = it.window();
	const [first] = again.received;
	expect(first).toMatchObject({
		question: {
			type: "new",
			refused: { userName: "agency", saves: true, place: 1 },
		},
	});
	expect(JSON.stringify(first)).not.toContain("wrong");
	expect(it.done).toEqual([]);
	await again.answer({ ...wrong, username: "agency", password: "right" });
	await browser.say({ type: "letIn" });
	expect(it.done).toMatchObject([
		[
			"create",
			{
				vaultId: "team",
				draft: {
					data: { url: origin, username: "agency", password: "right" },
				},
			},
		],
	]);
	expect(it.told[0]?.content).toMatchObject({ type: "saved", next: "undo" });

	const unsaved = setUp({ logins: [] });
	const other = unsaved.browser();
	await other.say(asked);
	await unsaved
		.window()
		.answer({ ...wrong, saves: false, username: "a", password: "b" });
	await other.say({ type: "letIn" });
	expect(unsaved.done).toEqual([]);
});

test("where the browser asks already, the window can answer the next time", async () => {
	const it = setUp();
	const browser = it.browser();
	await browser.say(asked);
	await it.window().answer({ type: "browser" });
	expect(it.window().received).toEqual([{ type: "idle" }]);
	expect(it.window("look").received).toEqual([
		{ type: "waiting", tabs: [{ tabId: 7, origin }] },
	]);
	const window = it.window(null);
	const expected = { type: "expect", tabId: 7, accountId: "a", itemId: "one" };
	await window.answer({ ...expected, origin } as FromServerWindow);
	expect(window.received.at(-1)).toEqual({ type: "ready" });
	const next = it.browser();
	await next.say(asked);
	expect(next.received).toEqual([given("one")] as never);

	// Another address has come into the tab meanwhile, or it took too long.
	const other = { ...expected, origin: "https://other.example" };
	await it.window(null).answer(other as FromServerWindow);
	const stranger = it.browser();
	await stranger.say(asked);
	expect(stranger.received).toEqual([]);
	await it.window().answer({ type: "browser" });
	await it.window(null).answer({ ...expected, origin } as FromServerWindow);
	setSystemTime(Date.now() + 31_000);
	const late = it.browser();
	await late.say(asked);
	expect(late.received).toEqual([]);
});

test("only the page that somebody opens may ask, and only for itself", () => {
	const page = {
		type: "main_frame",
		tabId: 7,
		isProxy: false,
		scheme: "basic",
		url: "https://stage.example/admin",
		challenger: { host: "stage.example", port: 443 },
	} as const;
	expect(isForPerson(page)).toBe(true);
	expect(isForPerson({ ...page, scheme: "Digest" })).toBe(true);
	const local = {
		...page,
		url: "http://[::1]:3000/",
		challenger: { host: "::1", port: 3000 },
	};
	expect(isForPerson(local)).toBe(true);
	for (const other of [
		{ type: "sub_frame" },
		{ type: "image" },
		{ tabId: -1 },
		{ isProxy: true },
		{ scheme: "ntlm" },
		{ challenger: { host: "other.example", port: 443 } },
		{ challenger: { host: "stage.example", port: 8443 } },
	] as const)
		expect(isForPerson({ ...page, ...other })).toBe(false);
});

test("the next question waits until the last window is gone", async () => {
	const it = setUp({ logins: [] });
	const browser = it.browser();
	await browser.say(asked);
	const window = it.window();
	const answer = { type: "new", saves: false, place: 0 } as const;
	await window.say({ ...answer, username: "a", password: "b" });
	expect(browser.received).toEqual([]);
	await window.leave();
	expect(browser.received).toHaveLength(1);
	await browser.say(asked);
	expect(it.windows).toEqual([7, 7]);
});

test("somebody who only looks is not the window with the question", async () => {
	const it = setUp();
	const browser = it.browser();
	await browser.say(asked);
	const other = it.window("look");
	await other.leave();
	expect(browser.received).toEqual([]);
	const window = it.window();
	const second = it.window();
	expect(second.received).toEqual([{ type: "idle" }]);
	await second.leave();
	await window.answer({ type: "choose", login: 0, byItself: false });
	expect(browser.received).toEqual([given("one")] as never);
});

import { expect, test } from "bun:test";
import type {
	RuntimeClient,
	ToDesktopApp,
} from "@bittery/client-runtime/client";
import { createAppLink, type ToAppWindow } from "../../src/runtime/app-link";
import { NO_APP } from "../../src/runtime/wake";
import { until } from "../until";

const settle = (ms = 5) => new Promise((resolve) => setTimeout(resolve, ms));
const TOUCH_ID = { hasHardware: true, isEnrolled: true, kind: "touchId" };

/** One end of a Port. The test plays the other one. */
function port<Received>() {
	const received: Received[] = [];
	const onMessage: ((message: unknown) => void)[] = [];
	const onDisconnect: (() => void)[] = [];
	const end = { isClosed: false };
	return {
		received,
		end,
		say: (message: unknown) => {
			for (const listen of onMessage) listen(message);
			return settle();
		},
		leave: () => {
			for (const listen of onDisconnect) listen();
			return settle();
		},
		port: {
			postMessage: (message: Received) => received.push(message),
			// As in Chrome, only the other end hears of it.
			disconnect: () => {
				end.isClosed = true;
			},
			onMessage: { addListener: (it: never) => onMessage.push(it) },
			onDisconnect: { addListener: (it: never) => onDisconnect.push(it) },
		} as unknown as chrome.runtime.Port,
	};
}

/** Core with one Account, which the test locks and opens. */
async function setUp({ lookEveryMs = 10_000 } = {}) {
	const followed: unknown[] = [];
	const colors: string[] = [];
	const apps: ReturnType<typeof port<ToDesktopApp>>[] = [];
	const core = {
		account: { accountId: "a", access: "locked", inDesktopApp: undefined } as {
			accountId: string;
			access: string;
			inDesktopApp?: string;
		},
		asksFor: [] as string[],
		opens: true,
		refuses: false,
		isEmpty: false,
		takes: true,
		taken: [] as unknown[],
		requests: 0,
	};
	const listeners = new Set<() => void>();
	const requests = () => core.asksFor.map((requestId) => ({ requestId }));
	const client = {
		session: () => ({
			subscribe: (listener: () => void) => {
				listeners.add(listener);
				return () => listeners.delete(listener);
			},
			getSnapshot: () => ({
				state: "locked",
				accounts: core.isEmpty ? [] : [core.account],
			}),
		}),
		followDesktopApp: async (_: string, accounts: unknown) => {
			followed.push(accounts);
			if (core.refuses && accounts !== null) throw new Error("no storage");
			return requests();
		},
		requestUnlockKey: async () => requests(),
		requestAccounts: async ({ asker }: { asker: string }) => {
			expect(asker).toBe("extension-1");
			core.requests += 1;
			return { requestId: `${core.requests}` };
		},
		takeAccounts: async (answer: unknown) => {
			core.taken.push(answer);
			if (!core.takes) throw new Error("it opens nothing");
			return ["a"];
		},
		unlockWithKey: async () => {
			if (!core.opens) throw new Error("another password");
		},
	} as unknown as RuntimeClient;
	const link = createAppLink(
		client,
		{
			id: "extension-1",
			connect: async () => {
				const app = port<ToDesktopApp>();
				apps.push(app);
				return app.port;
			},
			showColors: (it) => colors.push(it),
		},
		{ againAfterMs: 10, lookEveryMs },
	);
	await settle();
	const last = () => apps.at(-1) as (typeof apps)[number];
	const hear = (more: object = {}) =>
		last().say({
			type: "state",
			accounts: [],
			colors: "dark",
			biometrics: TOUCH_ID,
			...more,
		});
	const change = () => {
		for (const listener of listeners) listener();
		return settle();
	};
	return { link, core, followed, colors, apps, last, hear, change };
}

test("Core hears all that the app says, and its requests go to the app", async () => {
	const { core, followed, last, hear } = await setUp();
	core.asksFor = ["1"];
	const accounts = [{ serverUrl: "s", userId: "u", isOpen: true }];
	await hear({ accounts });
	expect(followed).toEqual([accounts]);
	expect(last().received).toEqual([
		{ type: "requestUnlockKey", request: { requestId: "1" } },
	] as never);
	await last().leave();
	expect(followed).toEqual([accounts, null]);
});

test("it connects again after the app was there, and not all the time without it", async () => {
	const { link, apps, last, hear } = await setUp();
	await last().leave();
	await settle(30);
	expect(apps).toHaveLength(1);
	for (let time = 0; time < 5; time += 1) link.look();
	expect(apps).toHaveLength(1);

	// Somebody has started the app and opens the window right away.
	link.serveWindow(port<ToAppWindow>().port);
	await settle();
	expect(apps).toHaveLength(2);

	await hear();
	await last().leave();
	await until(() => apps.length === 3);

	const later = await setUp({ lookEveryMs: 20 });
	await later.last().leave();
	await until(() => {
		later.link.look();
		return later.apps.length === 2;
	});
});

test("a click asks the app to open, and fetches the key when it is open there", async () => {
	const { link, core, last, hear } = await setUp();
	await hear();
	expect(await link.unlock()).toBe(false);
	expect(last().received).toEqual([]);

	core.account.inDesktopApp = "locked";
	expect(await link.unlock()).toBe(true);
	expect(await link.unlock(false)).toBe(true);
	expect(last().received).toEqual([
		{ type: "askToUnlock", withBiometrics: true },
		{ type: "askToUnlock", withBiometrics: false },
	]);

	core.account.inDesktopApp = "unlocked";
	core.asksFor = ["2"];
	for (const opens of [true, false]) {
		core.opens = opens;
		const unlocking = link.unlock();
		await settle();
		await last().say({ type: "unlockKey", answer: { requestId: "2" } });
		expect(await unlocking).toBe(opens);
	}
});

test("a key that opens nothing here leads to the password, and the app is not asked again", async () => {
	const { link, core, last, hear } = await setUp();
	const window = port<ToAppWindow>();
	link.serveWindow(window.port);
	core.asksFor = ["1"];
	core.opens = false;
	const accounts = [{ serverUrl: "s", userId: "u", isOpen: true }];
	await hear({ accounts });
	await last().say({ type: "unlockKey", answer: { requestId: "1" } });
	expect(window.received.at(-1)?.hasRefused).toBe(true);
	core.asksFor = [];
	await hear({ accounts });
	expect(window.received.at(-1)?.hasRefused).toBe(true);
	expect(last().received).toHaveLength(1);
	await hear({ accounts: [{ ...accounts[0], isOpen: false }] });
	expect(window.received.at(-1)?.hasRefused).toBe(false);
});

test("a browser without an entry of the app says that no app has the Account", async () => {
	const { followed, last } = await setUp();
	await last().say(NO_APP);
	await last().leave();
	expect(followed).toEqual([[], null]);
});

test("somebody who waits for the app is not left waiting when it goes", async () => {
	const { link, core, last, hear } = await setUp();
	core.account.inDesktopApp = "unlocked";
	await hear();
	core.asksFor = ["3"];
	const unlocking = link.unlock();
	await settle();
	await last().leave();
	expect(await unlocking).toBe(false);
});

test("a window hears of the app once it is known whether that opens by itself", async () => {
	const { link, core, last, hear } = await setUp();
	const window = port<ToAppWindow>();
	link.serveWindow(window.port);
	await settle();
	expect(window.received).toEqual([]);

	core.asksFor = ["1"];
	await hear();
	window.received.length = 0;
	const later = port<ToAppWindow>();
	link.serveWindow(later.port);
	await settle();
	expect(later.received).toEqual([]);
	await last().say({ type: "unlockKey", answer: { requestId: "1" } });
	expect(later.received.at(-1)).toEqual({
		biometrics: TOUCH_ID,
		hasRefused: false,
		canConnect: false,
		connecting: null,
	} as never);

	await later.say({ type: "lock" });
	await later.say({ type: "use" });
	await later.say({ type: "use" });
	expect(last().received.slice(1)).toEqual([
		{ type: "lock" },
		{ type: "noteUse" },
	]);
});

test("the colours follow only an app that has the same Account", async () => {
	const { core, colors, hear } = await setUp();
	await hear();
	expect(colors).toEqual([]);
	core.account.inDesktopApp = "locked";
	await hear();
	await hear();
	await hear({ colors: "light" });
	expect(colors).toEqual(["dark", "light"]);
});

test("when Core cannot follow, it hears that the app is gone, and later it is tried again", async () => {
	const { core, followed, apps, last, hear } = await setUp({
		lookEveryMs: 100,
	});
	core.refuses = true;
	const accounts = [{ serverUrl: "s", userId: "u", isOpen: true }];
	await hear({ accounts });
	expect(last().end.isClosed).toBe(true);
	expect(followed).toEqual([accounts, null]);
	core.refuses = false;
	expect(apps).toHaveLength(1);
	await until(() => apps.length === 2);
	await hear({ accounts });
	expect(followed.at(-1)).toEqual(accounts);
});

test("what the app has said counts for an Account that comes later", async () => {
	const { core, followed, hear, change } = await setUp();
	await change();
	const accounts = [{ serverUrl: "s", userId: "u", isOpen: false }];
	await hear({ accounts });
	await change();
	expect(followed).toEqual([accounts]);
	core.account = { accountId: "b", access: "unlocked" };
	await change();
	expect(followed).toEqual([accounts, accounts]);
	await change();
	expect(followed).toHaveLength(2);
});

const ACCOUNTS = [{ serverUrl: "s", userId: "u", isOpen: true }];

/** Nobody is signed in here, and the app has an Account. */
async function firstStart() {
	const it = await setUp();
	it.core.isEmpty = true;
	await it.hear({ accounts: ACCOUNTS });
	const window = port<ToAppWindow>();
	it.link.serveWindow(window.port);
	await settle();
	const connecting = () => window.received.at(-1)?.connecting;
	const said = (type: string) =>
		it.last().received.filter((message) => message.type === type);
	return { ...it, window, connecting, said };
}

test("the Accounts of the app are stored before it hears that they are here", async () => {
	const { core, window, last, connecting, said } = await firstStart();
	expect(window.received.at(-1)).toMatchObject({
		canConnect: true,
		connecting: null,
	});
	await window.say({ type: "connect" });
	// A second click asks nobody again.
	await window.say({ type: "connect" });
	expect(said("requestAccounts")).toEqual([
		{ type: "requestAccounts", request: { requestId: "1" } },
	] as never);
	expect(connecting()).toBe("asks");
	// The window closes as soon as the app comes to the front.
	await window.leave();
	const other = { requestId: "7", publicKey: "k", sealed: "s" };
	await last().say({ type: "accounts", answer: other });
	expect(core.taken).toEqual([]);
	const answer = { ...other, requestId: "1" };
	await last().say({ type: "accounts", answer });
	expect(core.taken).toEqual([answer]);
	expect(said("accountsTaken")).toEqual([
		{ type: "accountsTaken", requestId: "1" },
	]);
	await last().say({ type: "accounts", answer });
	expect(core.taken).toHaveLength(1);
});

test("after a no, and after what opens nothing, somebody can try again", async () => {
	const { core, window, last, connecting, said } = await firstStart();
	await window.say({ type: "connect" });
	await last().say({ type: "accountsRefused", requestId: "7" });
	expect(connecting()).toBe("asks");
	await last().say({ type: "accountsRefused", requestId: "1" });
	expect(connecting()).toBe("refused");

	core.takes = false;
	await window.say({ type: "connect" });
	const answer = { requestId: "2", publicKey: "k", sealed: "s" };
	await last().say({ type: "accounts", answer });
	expect(connecting()).toBe("refused");
	expect(said("accountsTaken")).toEqual([]);

	await window.say({ type: "connect" });
	expect(connecting()).toBe("asks");
	await last().leave();
	expect(connecting()).toBeNull();
});

test("whoever has an Account here is not offered those of the app", async () => {
	const { link, hear } = await setUp();
	const window = port<ToAppWindow>();
	link.serveWindow(window.port);
	await hear({ accounts: ACCOUNTS });
	expect(window.received.at(-1)?.canConnect).toBe(false);
});

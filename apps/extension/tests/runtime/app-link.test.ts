import { expect, test } from "bun:test";
import type {
	RuntimeClient,
	ToDesktopApp,
} from "@bittery/client-runtime/client";
import { createAppLink, type ToAppWindow } from "../../src/runtime/app-link";

const settle = (ms = 5) => new Promise((resolve) => setTimeout(resolve, ms));
const TOUCH_ID = { hasHardware: true, isEnrolled: true, kind: "touchId" };

/** One end of a Port. The test plays the other one. */
function port<Received>() {
	const received: Received[] = [];
	const onMessage: ((message: unknown) => void)[] = [];
	const onDisconnect: (() => void)[] = [];
	return {
		received,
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
			disconnect: () => {},
			onMessage: { addListener: (it: never) => onMessage.push(it) },
			onDisconnect: { addListener: (it: never) => onDisconnect.push(it) },
		} as unknown as chrome.runtime.Port,
	};
}

/** Core with one Account, which the test locks and opens. */
async function setUp() {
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
	};
	const requests = () => core.asksFor.map((requestId) => ({ requestId }));
	const client = {
		session: () => ({
			subscribe: () => () => {},
			getSnapshot: () => ({ state: "locked", accounts: [core.account] }),
		}),
		followDesktopApp: async (_: string, accounts: unknown) => {
			followed.push(accounts);
			return requests();
		},
		requestUnlockKey: async () => requests(),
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
		{ againAfterMs: 10, lookEveryMs: 100 },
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
	return { link, core, followed, colors, apps, last, hear };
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
	await settle(100);
	link.look();
	await settle();
	expect(apps).toHaveLength(2);

	// Somebody has started the app and opens the window right away.
	await last().leave();
	link.serveWindow(port<ToAppWindow>().port);
	await settle();
	expect(apps).toHaveLength(3);

	await hear();
	await last().leave();
	await settle(30);
	expect(apps).toHaveLength(4);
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
	expect(later.received).toEqual([
		{ type: "state", biometrics: TOUCH_ID },
	] as never);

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

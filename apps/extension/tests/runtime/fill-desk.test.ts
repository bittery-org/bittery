import { expect, test } from "bun:test";
import { createFillDesk } from "../../src/runtime/fill-desk";
import type {
	FromFillPage,
	ToFillPage,
	ToFillWindow,
} from "../../src/runtime/fill-messages";

const bank = { origin: "https://leine-bank.example", tabId: 7 };
const wish = { ...bank, accountId: "a", itemId: "bank", isForeign: false };
const wanted: FromFillPage = {
	type: "wanted",
	values: ["userName", "password"],
};
const values = { userName: "mira", password: "secret" };
const settle = () => new Promise((resolve) => setTimeout(resolve, 2));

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

function setUp(answer: () => Promise<unknown> = async () => values) {
	const asked: unknown[] = [];
	const desk = createFillDesk(
		{
			fillIn: async (input: unknown) => {
				asked.push(input);
				return (await answer()) as never;
			},
		},
		30,
	);
	const window = port<ToFillWindow>();
	desk.serveWindow(window.port);
	const page = (website = bank) => {
		const end = port<ToFillPage>();
		desk.serveWebsite(end.port, website);
		return end;
	};
	return { asked, window, page };
}

test("the page that was chosen gets the values, for the address of its Port", async () => {
	const { asked, window, page } = setUp();
	await window.say(wish);
	expect(window.received).toEqual(["ready"]);
	const tab = page();
	await tab.say({ ...wanted, address: "https://other.example", itemId: "x" });
	expect(asked).toEqual([
		{
			accountId: "a",
			itemId: "bank",
			isForeign: false,
			address: bank.origin,
			wanted: ["userName", "password"],
		},
	]);
	expect(tab.received).toEqual([values]);
	await tab.say({ type: "done" });
	// The window hears that it worked, and never what it was.
	expect(window.received).toEqual(["ready", "filled"]);
});

test("nobody gets anything without a choice, in another tab or a second time", async () => {
	const { asked, window, page } = setUp();
	expect(page().end.isClosed).toBe(true);
	await window.say(wish);
	expect(page({ ...bank, tabId: 8 }).end.isClosed).toBe(true);
	const tab = page();
	expect(page().end.isClosed).toBe(true);
	await tab.say(wanted);
	expect(asked).toHaveLength(1);
});

test("a page that came into the tab after the person looked gets nothing", async () => {
	for (const isForeign of [false, true]) {
		const { asked, window, page } = setUp();
		await window.say({ ...wish, isForeign });
		const other = page({ ...bank, origin: "https://other.example" });
		expect(other.end.isClosed).toBe(true);
		await other.say(wanted);
		expect(asked).toEqual([]);
		expect(window.received).toEqual(["ready", "nothing"]);
	}
});

test("a page without a field, and one that Core refuses, get nothing", async () => {
	const nothing = setUp();
	await nothing.window.say(wish);
	const empty = nothing.page();
	await empty.say({ type: "wanted", values: ["privateKey", 1] });
	expect(nothing.asked).toEqual([]);
	expect(empty.end.isClosed).toBe(true);
	expect(nothing.window.received).toEqual(["ready", "nothing"]);

	const refused = setUp(async () => {
		throw new Error("refused");
	});
	await refused.window.say(wish);
	const tab = refused.page();
	await tab.say(wanted);
	expect(tab.received).toEqual([]);
	expect(refused.window.received).toEqual(["ready", "nothing"]);
});

test("a choice ends with its window and after a short time", async () => {
	const closed = setUp();
	await closed.window.say(wish);
	closed.window.leave();
	expect(closed.page().end.isClosed).toBe(true);

	const late = setUp();
	await late.window.say(wish);
	await new Promise((resolve) => setTimeout(resolve, 40));
	expect(late.window.received).toEqual(["ready", "nothing"]);
	expect(late.page().end.isClosed).toBe(true);
});

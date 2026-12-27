import { expect, test } from "bun:test";
import { createFillDesk } from "../../src/runtime/fill-desk";
import type {
	FromFillPage,
	ToFillPage,
	ToFillWindow,
} from "../../src/runtime/fill-messages";
import { until } from "../until";

const bank = { origin: "https://leine-bank.example", tabId: 7 };
const wish = { ...bank, accountId: "a", itemId: "bank", isForeign: false };
const wanted: FromFillPage = {
	type: "wanted",
	values: ["userName", "password"],
};
const values = [{ value: "password", text: "secret" }];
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

function setUp(
	answer: () => Promise<unknown> = async () => values,
	hasMore = false,
	/** Whatever ends by itself takes as long as in the browser, unless a test waits for it. */
	times: { pageAnswersMs?: number; stepsForMs?: number } = {},
) {
	const asked: unknown[] = [];
	const next: unknown[] = [];
	/** What Core says to the pages after the first one, and where the tab is. */
	const later = { values: [] as unknown[], hasMore: true };
	const tab = { address: `${bank.origin}/login`, looks: 0 };
	const desk = createFillDesk(
		{
			fillIn: async (input: unknown) => {
				asked.push(input);
				return { values: await answer(), hasMore } as never;
			},
			fillInNext: async (input: unknown) => {
				next.push(input);
				return { ...later } as never;
			},
		},
		async () => {
			tab.looks += 1;
			return tab;
		},
		{ lookEveryMs: 5, ...times },
	);
	const window = port<ToFillWindow>();
	desk.serveWindow(window.port);
	const page = (website = bank) => {
		const end = port<ToFillPage>();
		desk.serveWebsite(end.port, website);
		return end;
	};
	return { asked, next, later, tab, window, page, desk };
}

test("of a card or a person the page gets only what somebody has read", async () => {
	const { asked, desk, page } = setUp();
	desk.allow({ ...wish, only: ["name", "postalCode"] });
	const values = ["postalCode", "phone", "name", "dateOfBirth"];
	await page().say({ type: "wanted", values });
	expect(asked).toMatchObject([{ wanted: ["name", "postalCode"] }]);
	// Nothing of it is left when the page wants something else altogether.
	desk.allow({ ...wish, only: ["name"] });
	const other = page();
	await other.say({ type: "wanted", values: ["phone"] });
	desk.allow(wish);
	await page().say({ type: "wanted", values: ["name", "cardNumber"] });
	expect(asked).toHaveLength(1);
	expect(other.end.isClosed).toBe(true);
});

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
			place: "7",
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

	const late = setUp(undefined, false, { pageAnswersMs: 30 });
	await late.window.say(wish);
	await until(() => late.window.received.length > 1);
	expect(late.window.received).toEqual(["ready", "nothing"]);
	expect(late.page().end.isClosed).toBe(true);
});

const step = (userName: string | null = null) => ({
	type: "next",
	values: ["password", "cardNumber", 1],
	userName,
});

test("after a choice the next page gets what Core gives it, until that is all", async () => {
	const { next, later, tab, window, page } = setUp(undefined, true);
	expect(page().end.isClosed).toBe(true);
	await window.say(wish);
	const first = page();
	await first.say(wanted);
	await first.say({ type: "done" });
	await settle();
	later.values = values;
	later.hasMore = false;
	const second = page();
	await second.say({ ...step("mira"), address: "https://other.example" });
	expect(next).toEqual([
		{
			place: "7",
			address: bank.origin,
			wanted: ["password", "cardNumber"],
			userName: "mira",
		},
	]);
	expect(second.received).toEqual([values]);
	// Nothing is left, so nobody looks or answers any more.
	expect(page().end.isClosed).toBe(true);
	const { looks } = tab;
	await new Promise((resolve) => setTimeout(resolve, 30));
	expect(tab.looks).toBeLessThanOrEqual(looks + 1);
});

test("Core hears of another website even when that has no field, and it can end there", async () => {
	const { next, later, tab, window, page } = setUp(undefined, true);
	await window.say(wish);
	await page().say(wanted);
	later.hasMore = false;
	tab.address = "https://other.example/advert";
	await until(() => next.length);
	expect(next).toMatchObject([
		{ address: "https://other.example", wanted: [], userName: null },
	]);
	expect(page().end.isClosed).toBe(true);
});

test("another tab gets no step, and after the time nobody does", async () => {
	const { next, window, page } = setUp(undefined, true, { stepsForMs: 50 });
	await window.say(wish);
	await page().say(wanted);
	expect(page({ ...bank, tabId: 8 }).end.isClosed).toBe(true);
	await until(() => page().end.isClosed);
	expect(next).toEqual([]);
});

test("somebody shows the fields while the window closes, and only in this page", async () => {
	const { asked, window, page, desk } = setUp(undefined, false, {
		pageAnswersMs: 30,
	});
	await window.say({ ...wish, points: true });
	expect(window.received).toEqual(["ready"]);
	window.leave();
	// Longer than a page may take that has its fields already.
	await new Promise((resolve) => setTimeout(resolve, 40));
	expect(desk.pointing({ ...bank, tabId: 8 })).toBeUndefined();
	const other = { ...bank, origin: "https://other.example" };
	expect(desk.pointing(other)).toBeUndefined();
	expect(desk.pointing(bank)).toBeDefined();
	await page().say(wanted);
	expect(asked).toHaveLength(1);
	expect(desk.pointing(bank)).toBeUndefined();
});

test("whoever stops showing the fields has chosen nothing", async () => {
	const { window, page, desk } = setUp();
	await window.say({ ...wish, points: true });
	desk.pointing(bank)?.cancel();
	expect(page().end.isClosed).toBe(true);
	// Without that wish nobody shows anything.
	await window.say(wish);
	expect(desk.pointing(bank)).toBeUndefined();
});

test("a made password goes once into the page that it is for, and nothing of an Item with it", async () => {
	const { asked, page, desk } = setUp();
	const made = { ...bank, made: "made just now" };
	desk.allow(made);
	const other = page({ ...bank, origin: "https://other.example" });
	expect(other.end.isClosed).toBe(true);
	desk.allow(made);
	const tab = page();
	await tab.say({ type: "wanted", values: ["newPassword", "password"] });
	expect(tab.received as unknown[]).toEqual([
		[{ value: "newPassword", text: "made just now" }],
	]);
	expect(asked).toEqual([]);
	expect(page().end.isClosed).toBe(true);
	desk.allow(made);
	const wrong = page();
	await wrong.say(wanted);
	expect(wrong.received).toEqual([]);
	expect(wrong.end.isClosed).toBe(true);
});

test("a login that has nothing for the page has filled in nothing", async () => {
	const { window, page } = setUp(async () => [], true);
	await window.say(wish);
	const tab = page();
	await tab.say(wanted);
	expect(tab.received).toEqual([]);
	expect(tab.end.isClosed).toBe(true);
	expect(window.received).toEqual(["ready", "nothing"]);
});

test("whoever wants a single value gets only this one, here and later", async () => {
	const { asked, tab, desk, page } = setUp(undefined, false);
	desk.allow({ ...wish, only: ["password"] });
	await page().say(wanted);
	expect(asked).toEqual([
		{
			accountId: "a",
			itemId: "bank",
			isForeign: false,
			address: bank.origin,
			wanted: ["password"],
			place: null,
		},
	]);
	await new Promise((resolve) => setTimeout(resolve, 20));
	expect(tab.looks).toBe(0);
});

test("neither a reload nor a history change inherits a fill for the same origin", async () => {
	const url = `${bank.origin}/sign-in`;
	for (const changed of [
		{ documentId: "replacement", url },
		{ documentId: "shown", url: `${bank.origin}/new` },
	]) {
		const { window, asked, page } = setUp();
		await window.say({ ...wish, documentId: "shown", url });
		const tab = page({ ...bank, ...changed });
		await tab.say(wanted);
		expect(tab.end.isClosed).toBe(true);
		expect(asked).toEqual([]);
	}
});

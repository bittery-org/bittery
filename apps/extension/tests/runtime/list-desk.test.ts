import { expect, test } from "bun:test";
import type { RuntimeClient } from "@bittery/client-runtime/client";
import type { FillWish, MadeWish } from "../../src/runtime/fill-messages";
import { createListDesk } from "../../src/runtime/list-desk";
import type {
	ListContent,
	PageRatio,
	ToListPage,
} from "../../src/runtime/list-messages";
import type { Question } from "../../src/runtime/save-desk";
import type { SaveAnswer } from "../../src/runtime/save-messages";

const bank = { origin: "https://leine-bank.example", tabId: 7 };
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

const store = <Value>(first: Value) => {
	let value = first;
	const listeners = new Set<() => void>();
	return {
		subscribe: (listener: () => void) => {
			listeners.add(listener);
			return () => listeners.delete(listener);
		},
		getSnapshot: () => value,
		change: (next: Value) => {
			value = next;
			for (const listener of [...listeners]) listener();
			return settle();
		},
	};
};
const card = (itemId: string, last4: string) => ({
	itemId,
	vaultId: "home",
	data: {
		category: "credit-card",
		data: { title: itemId, cardNumber: `424242424242${last4}`, cvv: "123" },
	},
});

function setUp({
	access = "unlocked",
	logins = [LOGIN],
	similar = undefined as unknown,
	sameHost = undefined as unknown,
	question = undefined as Question | undefined,
	isPointing = false,
	canNote = true,
	accounts = undefined as { accountId: string; access: string }[] | undefined,
	codes = [] as string[],
	hasField = true,
} = {}) {
	const session = store({
		state: access,
		accounts: accounts ?? [{ accountId: "a", access }],
	});
	const allowed: (FillWish | MadeWish)[] = [];
	const noted: unknown[] = [];
	const recipes: unknown[] = [];
	const windows: number[] = [];
	const cancelled: number[] = [];
	/** The way back from the window. */
	const went: string[] = [];
	/** The tabs with a hint at the sign of Bittery, as it comes and goes. */
	const hints: [number, boolean][] = [];
	const asked: string[] = [];
	const client = {
		session: () => session,
		items: () =>
			store({
				state: "ready",
				value: {
					vaults: [{ vaultId: "home", name: "Private", color: "teal" }],
					items: [
						card("Family card", "5100"),
						card("Own card", "4242"),
						...codes.map((itemId) => ({
							itemId,
							vaultId: "home",
							hasTotp: true,
							data: { category: "login", data: { title: itemId } },
						})),
					],
					lastUsed: { items: { "Own card": "2026-12-24T10:00:00Z" } },
				},
			}),
		makePassword: async (recipe: unknown) => {
			recipes.push(recipe);
			return { password: "made just now" };
		},
		noteMadePassword: async (input: unknown) => {
			if (!canNote) throw new Error("full");
			noted.push(input);
		},
		findLogins: async (origin: string) => {
			asked.push(origin);
			return { logins, similar, sameHost };
		},
	} as unknown as RuntimeClient;
	const desk = createListDesk(client, {
		allow: (wish) => allowed.push(wish),
		pointing: ({ tabId }) =>
			isPointing
				? { accountId: "a", cancel: () => cancelled.push(tabId) }
				: undefined,
		openWindow: async (tabId) => windows.push(tabId) > 0,
		closeWindow: () => went.push("close"),
		listAgain: async (tabId) => {
			went.push(`list ${tabId}`);
			return hasField;
		},
		questionFor: () => question,
		hint: (tabId, isThere) => hints.push([tabId, isThere]),
		activeAccount: () => "a",
	});
	const open = async (kind: string, website = bank, more = {}) => {
		const page = port<ToListPage>();
		desk.serveWebsite(page.port, website);
		await page.say({
			type: "open",
			kind,
			origin: "https://other.example",
			...more,
		});
		const [first] = page.received;
		return { page, id: first?.type === "show" ? first.id : "" };
	};
	const frame = async (id: string, tabId = bank.tabId) => {
		const end = port<ListContent | PageRatio>();
		desk.serveFrame(end.port, tabId);
		await end.say({ type: "hello", id });
		return end;
	};
	const changeTo = (accounts: { accountId: string; access: string }[]) =>
		session.change({ state: accounts[0]?.access ?? "", accounts });
	const change = (access: string) => changeTo([{ accountId: "a", access }]);
	return {
		allowed,
		noted,
		recipes,
		windows,
		cancelled,
		went,
		hints,
		asked,
		open,
		frame,
		change,
		changeTo,
	};
}

const LOGIN = {
	accountId: "a",
	itemId: "bank",
	vaultId: "home",
	title: "Leine Bank",
	userName: "mira",
	address: "https://leine-bank.example",
	isExact: true,
	losesEncryption: false,
};

test("a choice in the frame lets the page ask for this one login", async () => {
	const { allowed, asked, open, frame } = setUp();
	const { page, id } = await open("login");
	// The page itself hears nothing about what is in the list.
	expect(page.received).toEqual([
		{ type: "show", id },
		{ type: "marked", isMarked: true },
	]);
	expect(asked).toEqual([bank.origin]);
	const list = await frame(id);
	expect(list.received).toMatchObject([
		{ type: "rows", rows: [{ title: "mira", note: "Private" }] },
	]);
	expect(allowed).toEqual([]);
	await list.say({ type: "choose", row: 0 });
	expect(allowed).toEqual([
		{ ...bank, accountId: "a", itemId: "bank", isForeign: false },
	]);
	expect(page.received.slice(1)).toEqual([
		{ type: "marked", isMarked: true },
		{ type: "fill" },
		{ type: "close", isFieldNext: false },
	]);
});

test("the frame knows how large the page is, also when somebody zooms", async () => {
	const { open, frame } = setUp();
	const { page, id } = await open("login");
	await page.say({ type: "ratio", ratio: 2 });
	const list = await frame(id);
	expect(list.received.slice(1)).toEqual([{ type: "ratio", ratio: 2 }]);
	await page.say({ type: "ratio", ratio: 3 });
	expect(list.received.slice(2)).toEqual([{ type: "ratio", ratio: 3 }]);
});

test("a frame without the right id gets nothing", async () => {
	const { open, frame } = setUp();
	const { id } = await open("login");
	for (const list of [
		await frame(""),
		await frame("something else"),
		await frame(id, 8),
	]) {
		expect(list.end.isClosed).toBe(true);
		expect(list.received).toEqual([]);
	}
	expect((await frame(id)).received).toHaveLength(1);
	// It counts for one frame.
	expect((await frame(id)).end.isClosed).toBe(true);
});

test("a list that is gone chooses nothing", async () => {
	const { allowed, open, frame } = setUp();
	const { page, id } = await open("login");
	const list = await frame(id);
	page.leave();
	expect(list.end.isClosed).toBe(true);
	expect((await frame(id)).end.isClosed).toBe(true);
	expect(allowed).toEqual([]);
});

test("cards show four digits, the last used one first, and nothing without encryption", async () => {
	const { open, frame } = setUp();
	const values = ["cardNumber"];
	const { id } = await open("card", bank, { values });
	const [content] = (await frame(id)).received;
	expect(content).toMatchObject({
		rows: [
			{ title: "Own card", note: "•••• 4242 · Private" },
			{ title: "Family card", note: "•••• 5100 · Private" },
		],
	});
	expect(JSON.stringify(content)).not.toContain("4242424242");
	expect(JSON.stringify(content)).not.toContain("123");
	const shop = { ...bank, origin: "http://shop.example" };
	const { page } = await open("card", shop, { values });
	expect(page.received).toEqual([]);
	expect(page.end.isClosed).toBe(true);
});

test("a list goes with the Account that is in it", async () => {
	const codes = { codes: [] as string[] };
	const both = [
		{ accountId: "a", access: "unlocked" },
		{ accountId: "b", access: "unlocked" },
	];
	for (const [kind, more] of [
		["login", {}],
		["card", { values: ["cardNumber"] }],
	] as const) {
		const { open, frame, changeTo } = setUp({ ...codes, accounts: both });
		const { page, id } = await open(kind, bank, more);
		const list = await frame(id);
		await changeTo([both[0], { accountId: "b", access: "locked" }]);
		expect(list.end.isClosed).toBe(kind === "card");
		await changeTo([
			{ accountId: "a", access: "locked" },
			{ accountId: "b", access: "locked" },
		]);
		expect(list.end.isClosed).toBe(true);
		expect(page.received.at(-1)).toEqual({ type: "close", isFieldNext: false });
	}
});

test("while it is locked the list only leads to the window", async () => {
	const locked = setUp({ access: "locked" });
	const list = await locked.frame((await locked.open("login")).id);
	expect(list.received).toEqual([{ type: "locked", biometrics: null }]);
	await list.say({ type: "choose", row: 0 });
	expect(locked.allowed).toEqual([]);
	await list.say({ type: "unlock" });
	expect(locked.windows).toEqual([7]);
	expect(list.end.isClosed).toBe(true);
	const nobody = setUp({ access: "signedOut" });
	expect((await nobody.open("login")).page.end.isClosed).toBe(true);
});

test("a page without a login of its own hears nothing, and only the sign of Bittery has a hint", async () => {
	const none = { logins: [] };
	for (const [found, hints] of [
		[none, []],
		[{ ...none, similar: { isSuspicious: true } }, [[7, true]]],
		[{ ...none, similar: { isSuspicious: false } }, [[7, true]]],
		[{ ...none, sameHost: [LOGIN] }, [[7, true]]],
	] as const) {
		const it = setUp({ ...found, logins: [] });
		const { page } = await it.open("login");
		expect(page.received).toEqual([]);
		expect(page.end.isClosed).toBe(true);
		expect(it.hints).toEqual([...hints] as never);
		// It says that there is something, so it goes with the lock.
		await it.change("locked");
		expect(it.hints).toHaveLength(hints.length * 2);
		expect(it.hints.slice(hints.length)).toEqual(
			hints.map(([tabId]) => [tabId, false]) as never,
		);
	}
});

test("a login of another address names it, and nobody takes it with Enter", async () => {
	const other = {
		...LOGIN,
		address: "https://intern.leine-bank.example",
		isExact: false,
	};
	const { allowed, open, frame } = setUp({ logins: [other] });
	const { page, id } = await open("login");
	const list = await frame(id);
	expect(list.received).toMatchObject([
		{
			marked: null,
			rows: [{ title: "mira", note: "intern.leine-bank.example · Private" }],
		},
	]);
	expect(page.received).toEqual([{ type: "show", id }]);
	await page.say({ type: "take" });
	expect(list.received).toHaveLength(1);
	await list.say({ type: "choose", row: 0 });
	expect(allowed).toHaveLength(1);
});

test("whoever unlocks in the window goes on at the same field", async () => {
	const unlockFrom = async (hasField: boolean, isAgain = false) => {
		const it = setUp({ access: "locked", hasField });
		const list = await it.frame((await it.open("login")).id);
		await list.say({ type: "unlock" });
		expect(it.went).toEqual([]);
		await it.change("unlocked");
		if (isAgain) await it.change("unlocked");
		return it.went;
	};
	expect(await unlockFrom(true, true)).toEqual(["list 7", "close"]);
	// The page has gone on. Then the window shows what there is.
	expect(await unlockFrom(false)).toEqual(["list 7"]);

	// Nobody came from a page.
	const window = setUp({ access: "locked" });
	await window.open("login");
	await window.change("unlocked");
	expect(window.went).toEqual([]);
});

test("what was refused is never called saved, and can be tried again", async () => {
	const over = new AbortController();
	let isRefused = true;
	const answers: SaveAnswer[] = [];
	const saved = { type: "saved", vaultName: "Private", next: "undo" } as const;
	const { page, id, frame } = await (async () => {
		const it = setUp({
			question: {
				content: { type: "saveLocked", host: "shop.example", userName: "mira" },
				isOver: over.signal,
				answer: async (answer) => {
					answers.push(answer);
					if (isRefused) throw new Error("a line cannot be right");
					return saved;
				},
			},
		});
		return { ...(await it.open("question")), frame: it.frame };
	})();
	const card = await frame(id);
	const answer = { type: "save", place: 0 };
	await card.say({ type: "answer", answer });
	expect(card.received.slice(1)).toEqual([{ type: "failed" }] as never);
	expect(card.end.isClosed).toBe(false);
	isRefused = false;
	await card.say({ type: "answer", answer });
	expect(card.received.slice(2)).toEqual([saved] as never);
	expect(answers).toHaveLength(2);
	// It is about nothing any more, but the way back stays as long as it is shown.
	over.abort();
	expect(card.end.isClosed).toBe(false);
	await card.say({ type: "answer", answer: { type: "undo" } });
	expect(answers.at(-1)).toEqual({ type: "undo" });
	// The website hears nothing about it.
	expect(page.received).toEqual([{ type: "show", id }]);
});

test("the list cannot request Desktop unlock", async () => {
	const { windows, allowed, open, frame } = setUp({ access: "locked" });
	const { id } = await open("login");
	const list = await frame(id);
	await list.say({ type: "unlock" });
	expect(windows).toEqual([7]);
	expect(allowed).toEqual([]);
});

test("the frame says which field comes next, and its end is the end of it", async () => {
	const { cancelled, open, frame } = setUp({ isPointing: true });
	const { page, id } = await open("point");
	const pill = await frame(id);
	const host = "leine-bank.example";
	expect(pill.received as unknown[]).toEqual([
		{ type: "point", step: "userName", host },
	]);
	await page.say({ type: "point", step: "password", host: "other.example" });
	expect(pill.received.at(-1) as unknown).toEqual({
		type: "point",
		step: "password",
		host,
	});
	await pill.say({ type: "close" });
	expect(cancelled).toEqual([bank.tabId]);
	expect(page.received.at(-1)?.type).toBe("close");
});

test("a page alone cannot say that somebody shows it something", async () => {
	const { page } = await setUp().open("point");
	expect(page.received).toEqual([]);
	expect(page.end.isClosed).toBe(true);
});

test("a strong password is noted before the page may ask for it", async () => {
	const { allowed, noted, recipes, open, frame } = setUp();
	const { page, id } = await open("newPassword");
	const list = await frame(id);
	expect(list.received as unknown[]).toEqual([
		{ type: "newPassword", length: 16, longest: 40 },
	]);
	await list.say({ type: "makePassword", length: 900, symbols: false });
	const recipe = { type: "characters", length: 40, digits: true };
	expect(recipes).toEqual([{ ...recipe, symbols: false }]);
	expect(noted).toMatchObject([
		{ accountId: "a", password: "made just now", address: bank.origin },
	]);
	expect(allowed).toEqual([{ ...bank, made: "made just now" }]);
	// The website only hears that it may ask.
	expect(JSON.stringify(page.received)).not.toContain("made just now");

	const full = setUp({ canNote: false });
	const other = await full.open("newPassword");
	const refused = await full.frame(other.id);
	await refused.say({ type: "makePassword", length: 16, symbols: true });
	expect(full.allowed).toEqual([]);
});

test("a new password fits into its field, and is not made without encryption", async () => {
	const lengthOf = async (longest: unknown, website = bank) => {
		const { open, frame } = setUp();
		const { id } = await open("newPassword", website, { longest });
		if (!id) return null;
		const [content] = (await frame(id)).received;
		return content?.type === "newPassword" ? content.length : null;
	};
	expect(await lengthOf(12)).toBe(12);
	expect(await lengthOf(null)).toBe(16);
	expect(await lengthOf("12")).toBe(16);
	// Core makes none that is so short.
	expect(await lengthOf(6)).toBeNull();
	const open = { ...bank, origin: "http://leine-bank.example" };
	expect(await lengthOf(null, open)).toBeNull();
});

test("the row says what of a card goes into the page, and that is all", async () => {
	const { allowed, open, frame } = setUp();
	const values = ["cardNumber", "phone", "cardExpiry", "secret"];
	const { id } = await open("card", bank, { values });
	const list = await frame(id);
	const gives = ["cardNumber", "cardExpiry"];
	expect(list.received).toMatchObject([{ type: "rows", kind: "card", gives }]);
	await list.say({ type: "choose", row: 0 });
	expect(allowed).toMatchObject([{ itemId: "Own card", only: gives }]);
	expect((await open("card", bank, { values: [] })).page.end.isClosed).toBe(
		true,
	);
});

const many = Array.from({ length: 30 }, (_, at) => ({
	...LOGIN,
	itemId: `login-${at}`,
	userName: at === 27 ? "Jörg@müller.example" : `person-${at}`,
}));

test("whoever writes finds a login among all of them, and without a hit the list goes", async () => {
	const { allowed, open, frame } = setUp({ logins: many });
	const { page, id } = await open("login");
	const list = await frame(id);
	const rows = () => {
		const last = list.received.at(-1);
		return last?.type === "rows" ? last.rows.map(({ title }) => title) : [];
	};
	expect(rows()).toHaveLength(20);
	expect(page.received.at(-1)).toEqual({ type: "marked", isMarked: true });
	await page.say({ type: "filter", text: "jorg MULLER" });
	expect(rows()).toEqual(["Jörg@müller.example"]);
	// Enter belongs to the page again.
	expect(page.received.at(-1)).toEqual({ type: "marked", isMarked: false });
	await page.say({ type: "take" });
	expect(list.received.at(-1)?.type).toBe("rows");
	await list.say({ type: "choose", row: 27 });
	expect(allowed).toMatchObject([{ itemId: "login-27" }]);

	const other = setUp({ logins: many });
	const none = await other.open("login");
	await none.page.say({ type: "filter", text: "nobody" });
	expect(none.page.received.at(-1)?.type).toBe("close");
	// A card belongs to no website, so none hears whether there is one like this.
	for (const text of ["Own", "nobody"]) {
		const { page } = await other.open("card", bank, { values: ["cardNumber"] });
		await page.say({ type: "filter", text });
		expect(page.received.at(-1)?.type).toBe("close");
	}
});

test("only the frame decides whether somebody has seen the marked row", async () => {
	const { allowed, open, frame } = setUp();
	const { page, id } = await open("login");
	const list = await frame(id);
	await page.say({ type: "take" });
	expect(list.received.at(-1) as unknown).toEqual({ type: "take" });
	expect(allowed).toEqual([]);
	// A list without rows has nothing for it.
	const locked = setUp({ access: "locked" });
	const { page: closed } = await locked.open("login");
	expect(closed.received).toHaveLength(1);
});

test("two that look the same say whose they are", async () => {
	const person = (accountId: string, email: string, host: string) => ({
		accountId,
		access: "unlocked",
		displayIdentity: { email, serverUrl: `https://${host}` },
	});
	const notes = async (...accounts: ReturnType<typeof person>[]) => {
		const logins = accounts.map(({ accountId }) => ({ ...LOGIN, accountId }));
		const { open, frame } = setUp({ logins, accounts });
		const list = await frame((await open("login")).id);
		const [content] = list.received;
		return content?.type === "rows" ? content.rows.map(({ note }) => note) : [];
	};
	expect(await notes(person("a", "mira@home.example", "one.example"))).toEqual([
		"Private",
	]);
	expect(
		await notes(
			person("a", "mira@home.example", "one.example"),
			person("b", "mira@work.example", "one.example"),
		),
	).toEqual(["Private · mira@home.example", "Private · mira@work.example"]);
	expect(
		await notes(
			person("a", "mira@home.example", "one.example"),
			person("b", "mira@home.example", "two.example"),
		),
	).toEqual([
		"Private · mira@home.example · one.example",
		"Private · mira@home.example · two.example",
	]);
});

test("where a page wants only a code, only logins that have one are there", async () => {
	const logins = [LOGIN, { ...LOGIN, itemId: "with-code", userName: "karla" }];
	const rows = async (codes: string[]) => {
		const { open, frame } = setUp({ logins, codes });
		const { page, id } = await open("login", bank, { isCode: true });
		if (page.end.isClosed) return "nothing";
		const [content] = (await frame(id)).received;
		return content?.type === "rows"
			? content.rows.map(({ title }) => title)
			: content?.type;
	};
	expect(await rows(["with-code"])).toEqual(["karla"]);
	expect(await rows([])).toBe("nothing");
});

test("choosing an inline row keeps the version displayed when it opened", async () => {
	const guard = { itemId: "bank", vaultId: "home", contentId: "original" };
	const login = { ...LOGIN, guard };
	const { open, frame, allowed } = setUp({ logins: [login] });
	const list = await frame((await open("login")).id);
	expect(JSON.stringify(list.received)).not.toContain("original");
	login.guard = { ...guard, contentId: "different" };
	await list.say({ type: "choose", row: 0 });
	expect(allowed[0]).toMatchObject({ guard });
});

test("two same-email Accounts in the companion can be chosen without a Server address", async () => {
	const accounts = ["local", "remote"].map((accountId) => ({
		accountId,
		access: "unlocked",
		displayIdentity: { email: "mira@example.com", serverUrl: "" },
	}));
	const { open, frame, allowed } = setUp({
		accounts,
		logins: accounts.map(({ accountId }) => ({ ...LOGIN, accountId })),
	});
	const list = await frame((await open("login")).id);
	const [content] = list.received;
	if (content?.type !== "rows") throw new Error("Missing Login choices");
	expect(content.rows.map((it) => it.note)).toEqual([
		"Private · mira@example.com · 1",
		"Private · mira@example.com · 2",
	]);
	await list.say({ type: "choose", row: 1 });
	expect(allowed[0]).toMatchObject({ accountId: "remote" });
});

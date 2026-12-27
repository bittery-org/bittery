import { afterEach, expect, setSystemTime, test } from "bun:test";
import type { RuntimeClient } from "@bittery/client-runtime/client";
import { createSaveDesk, placesIn } from "../../src/runtime/save-desk";
import { until } from "../until";

const origin = "https://kornblume.example";
const typed = { userName: "mira", password: "typed secret" };
const NEW = { type: "new", accountId: "a", vaultId: "home" };
const vault = { color: "teal", icon: "house", imageUrl: null };
const VAULTS = [
	{
		...vault,
		vaultType: "personal",
		vaultId: "home",
		name: "Private",
		role: "owner",
		members: [{}],
	},
	{
		...vault,
		vaultId: "read",
		name: "Read only",
		role: "read-only",
		members: [{}, {}],
	},
	{
		...vault,
		vaultId: "team",
		vaultType: "team",
		name: "Team",
		role: "member",
		members: [{}, {}, {}],
	},
];
/** Long enough for the desk to look a few times. Only for what does not happen. */
const wait = (ms = 25) => new Promise((resolve) => setTimeout(resolve, ms));
const MINUTE_MS = 60_000;
/** Moves the clock, and nobody has to wait for it. */
const later = (ms: number) => setSystemTime(Date.now() + ms);

afterEach(() => {
	setSystemTime();
});

function setUp({ saidAfterMs = 0 } = {}) {
	const done: unknown[] = [];
	const shownIn: number[] = [];
	const asked: unknown[] = [];
	const state = {
		answer: NEW as object,
		documentId: undefined as string | undefined,
		vaults: VAULTS,
		hasPasswordField: false,
		isThere: true,
		accounts: [{ accountId: "a", access: "unlocked" }],
		made: [] as object[],
		/** Core answers after this. */
		looks: Promise.resolve(),
		/** How often the desk has looked at the tab. */
		tabLooks: 0,
		/** And how often it has read all Items. */
		reads: 0,
		session: "unlocked",
		/** The Accounts whose Vaults are still on the way. */
		waitsFor: [] as string[],
		/** So often something goes wrong before it works. */
		failures: 0,
	};
	const arrivals = new Set<() => void>();
	let sessionChanged = () => {};
	const client = {
		session: () => ({
			subscribe: (listener: () => void) => {
				sessionChanged = listener;
				return () => {};
			},
			getSnapshot: () => ({ state: state.session, accounts: state.accounts }),
		}),
		items: (accountId: string) => ({
			subscribe: (listener: () => void) => {
				state.reads += 1;
				arrivals.add(listener);
				return () => arrivals.delete(listener);
			},
			getSnapshot: () => ({
				state: state.waitsFor.includes(accountId) ? "loading" : "ready",
				value: {
					vaults: state.vaults,
					items: [
						{
							itemId: "old",
							data: { category: "login", data: { password: "before" } },
						},
					],
				},
			}),
		}),
		findWhatToSave: async (input: unknown) => {
			asked.push(input);
			await state.looks;
			// As Core does it while it has no Vault.
			return state.waitsFor.length > 0 ? { type: "nothing" } : state.answer;
		},
		suggestItemValues: async ({ written }: { written: unknown }) => {
			expect(written).toEqual({ line: "website", text: "kornblume.example" });
			return { usernames: [], title: "Kornblume" };
		},
		createItem: async (input: unknown) => {
			done.push(input);
			state.answer = { type: "nothing" };
			return { itemId: "new" };
		},
		setLoginPassword: async (input: unknown) => done.push(input),
		trashItem: async (input: unknown) => done.push(input),
		moveItem: async (input: unknown) => done.push(input),
		setQuietWebsite: async (input: unknown) => done.push(input),
	} as unknown as RuntimeClient;
	const desk = createSaveDesk(
		client,
		{
			look: async () => {
				state.tabLooks += 1;
				if (state.failures-- > 0) throw new Error("Nobody answers.");
				const { isThere, hasPasswordField } = state;
				return isThere
					? {
							address: `${origin}/account`,
							documentId: state.documentId,
							hasPasswordField,
						}
					: null;
			},
			wasGenerated: async (_, password, site) =>
				state.made.some(
					(it) => it.password === password && it.website === site,
				),
			show: async (tabId) => shownIn.push(tabId),
			activeAccount: () => "a",
		},
		{ lookEveryMs: 5, saidAfterMs },
	);
	const send = (login: unknown, from = origin, tabId = 7) => {
		desk.serveWebsite(
			{
				disconnect: () => {},
				onDisconnect: { addListener: () => {} },
				onMessage: {
					addListener: (listener: (message: unknown) => void) =>
						listener(login),
				},
			} as unknown as chrome.runtime.Port,
			{ origin: from, tabId },
		);
	};
	/** The question in the tab, once there is one. */
	const question = (type?: string) =>
		until(() => {
			const now = desk.questionFor(7, undefined, state.documentId);
			return (type === undefined || now?.content.type === type) && now;
		});
	return {
		state,
		desk,
		question,
		done,
		shownIn,
		asked,
		send,
		signOut: () => {
			state.accounts = [];
			sessionChanged();
		},
		/** The Vaults of this Account come. */
		arrive: (accountId: string) => {
			state.waitsFor = state.waitsFor.filter((it) => it !== accountId);
			for (const listener of [...arrivals]) listener();
		},
		setAccess: (accountId: string, access: string) => {
			state.accounts = state.accounts.map((it) =>
				it.accountId === accountId ? { accountId, access } : it,
			);
			sessionChanged();
		},
	};
}

test("the vaults stand in the order in which somebody looks for them", async () => {
	const vaults = [
		["Office 12", "team"],
		["Private", "personal"],
		["office 2", "team"],
		["Bills", "personal"],
	].map(([name, vaultType]) => ({
		vaultId: name,
		name,
		vaultType,
		role: "owner",
		members: [],
	}));
	const items = () => ({
		subscribe: () => () => {},
		getSnapshot: () => ({ state: "ready", value: { vaults, items: [] } }),
	});
	const places = await placesIn({ items } as unknown as RuntimeClient, "a");
	expect(places.map(({ name }) => name)).toEqual([
		"Bills",
		"Private",
		"office 2",
		"Office 12",
	]);
});

test("it asks once the page has gone on, and never says the password", async () => {
	const { state, desk, done, shownIn, send } = setUp();
	state.hasPasswordField = true;
	send(typed);
	await wait();
	expect(desk.questionFor(7)).toBeUndefined();
	state.hasPasswordField = false;
	await until(() => shownIn.includes(7));
	const question = desk.questionFor(7);
	expect(question?.content).toEqual({
		type: "save",
		host: "kornblume.example",
		userName: "mira",
		places: [
			{
				accountId: "a",
				vaultId: "home",
				name: "Private",
				vault,
				isPersonal: true,
				people: 1,
			},
			{
				accountId: "a",
				vaultId: "team",
				name: "Team",
				vault,
				isPersonal: false,
				people: 3,
			},
		],
		suggested: 0,
	});
	expect(JSON.stringify(question?.content)).not.toContain("secret");
	expect(desk.questionFor(8)).toBeUndefined();
	const next = await question?.answer({ type: "save", place: 1 });
	expect(next).toEqual({ type: "saved", vaultName: "Team", next: "undo" });
	expect(done).toMatchObject([
		{
			accountId: "a",
			vaultId: "team",
			draft: {
				data: {
					title: "Kornblume",
					url: origin,
					username: "mira",
					password: "typed secret",
				},
			},
		},
	]);
	expect(desk.questionFor(7)).toBeUndefined();
	expect(question?.isOver.aborted).toBe(true);

	expect(await question?.answer({ type: "undo" })).toBeNull();
	expect(done.at(-1)).toEqual({ accountId: "a", itemId: "new" });
});

test("before the Vaults of every open Account are here nobody says that there is nothing to save", async () => {
	const it = setUp();
	it.state.accounts.push({ accountId: "b", access: "unlocked" });
	it.state.waitsFor = ["a", "b"];
	it.send(typed);
	await wait();
	it.arrive("a");
	await wait();
	// The other one may have this login.
	expect(it.state.tabLooks).toBeGreaterThan(1);
	expect(it.asked).toEqual([]);
	expect(it.shownIn).toEqual([]);
	it.arrive("b");
	expect((await it.question()).content.type).toBe("save");

	// Whoever unlocks has to wait for them once more.
	it.state.waitsFor = ["b"];
	it.setAccess("b", "locked");
	it.setAccess("b", "unlocked");
	const before = it.asked.length;
	it.send(typed);
	await wait();
	expect(it.asked).toHaveLength(before);
	it.arrive("b");
	await it.question();

	const starts = setUp();
	starts.state.session = "loading";
	starts.send(typed);
	await wait();
	expect(starts.asked).toEqual([]);
	starts.state.session = "unlocked";
	await starts.question();
});

test("what somebody typed is not lost when something fails once", async () => {
	const { state, question, send } = setUp();
	state.failures = 2;
	send(typed);
	expect((await question()).content.type).toBe("save");
	expect(state.tabLooks).toBeGreaterThan(2);
});

test("while the question stands there, nobody reads all Items again and again", async () => {
	const { state, send, question } = setUp();
	const login = { accountId: "a", itemId: "old", vaultId: "home" };
	state.answer = { type: "changed", logins: [login] };
	send(typed);
	expect((await question("change"))?.content).toMatchObject({
		logins: [{ vault }],
	});
	const { reads, tabLooks } = state;
	await until(() => state.tabLooks > tabLooks + 3);
	expect(state.reads).toBe(reads);
});

test("a changed login gets its old password again", async () => {
	const { state, question, done, send } = setUp();
	const login = { accountId: "a", itemId: "old", vaultName: "Private" };
	state.answer = { type: "changed", logins: [login] };
	send(typed);
	const asked = await question();
	await asked.answer({ type: "change", login: 0 });
	await asked.answer({ type: "undo" });
	expect(done).toEqual([
		{ accountId: "a", itemId: "old", password: "typed secret" },
		{ accountId: "a", itemId: "old", password: "before" },
	]);
});

test("where somebody never wants to be asked, only the website is noted", async () => {
	const { question, done, send } = setUp();
	send(typed);
	const next = await (await question()).answer({ type: "never" });
	expect(next).toBeNull();
	expect(done).toEqual([{ accountId: "a", address: origin, isQuiet: true }]);
});

test("a password that Bittery made here is saved by itself, and can go elsewhere", async () => {
	const { state, question: asked, done, send } = setUp();
	state.made = [{ password: "typed secret", website: origin }];
	state.hasPasswordField = true;
	send(typed);
	await wait();
	// The website has not taken it yet.
	expect(done).toEqual([]);
	state.hasPasswordField = false;
	const question = await asked();
	expect(done).toHaveLength(1);
	expect(done[0]).toMatchObject({ vaultId: "home" });
	expect(question.content).toEqual({
		type: "saved",
		vaultName: "Private",
		next: "move",
	});
	const where = await question.answer({ type: "move" });
	expect(where).toMatchObject({ type: "save", isSaved: true, suggested: 0 });
	const moved = await question.answer({ type: "save", place: 1 });
	expect(moved).toMatchObject({ vaultName: "Team", next: "undo" });
	expect(done.slice(1)).toEqual([
		{ accountId: "a", itemId: "new", targetVaultId: "team" },
	]);
	// Only the move goes back, and nobody loses the login.
	const back = await question.answer({ type: "undo" });
	expect(back).toEqual({ type: "saved", vaultName: "Private", next: null });
	expect(done.slice(2)).toEqual([
		{ accountId: "a", itemId: "new", targetVaultId: "home" },
	]);
});

test("nothing is saved by itself for others to see, or when it was typed or made elsewhere", async () => {
	for (const [vaultId, made] of [
		["team", { password: "typed secret", website: origin }],
		["home", { password: "typed secret", website: "https://other.example" }],
		["home", { password: "typed secret" }],
		["home", { password: "another", website: origin }],
	] as const) {
		const { state, question, done, send } = setUp();
		state.answer = { ...NEW, vaultId };
		state.made = [made];
		send(typed);
		expect((await question()).content.type).toBe("save");
		expect(done).toEqual([]);
	}
});

test("nothing is left after an answer, a refusal, some time or without the tab", async () => {
	const said = setUp();
	said.send(typed);
	await (await said.question()).answer({ type: "notNow" });
	await wait();
	expect(said.desk.questionFor(7)).toBeUndefined();
	expect(said.done).toEqual([]);

	const refused = setUp();
	refused.state.hasPasswordField = true;
	refused.send(typed);
	later(MINUTE_MS);
	await until(() => refused.state.tabLooks);
	refused.state.hasPasswordField = false;
	await wait();
	expect(refused.desk.questionFor(7)).toBeUndefined();

	for (const end of [
		(it: ReturnType<typeof setUp>) => {
			it.state.isThere = false;
		},
		(it: ReturnType<typeof setUp>) => it.signOut(),
		() => later(6 * MINUTE_MS),
	]) {
		const it = setUp();
		it.send(typed);
		const question = await it.question();
		end(it);
		await until(() => question.isOver.aborted);
		expect(it.desk.questionFor(7)).toBeUndefined();
	}
});

test("a name from the page before belongs to the password, but only on the same website", async () => {
	const { asked, send } = setUp();
	send({ userName: "mira", password: "" });
	await wait();
	expect(asked).toEqual([]);
	send({ userName: "", password: "typed secret" });
	expect(await until(() => asked[0])).toMatchObject({
		typed: { address: origin, ...typed },
		page: `${origin}/account`,
		accountId: "a",
	});
	const other = setUp();
	other.send({ userName: "mira", password: "" });
	other.send({ userName: "", password: "x" }, "https://other.example");
	expect(await until(() => other.asked[0])).toMatchObject({
		typed: { userName: "" },
	});
});

test("the name stays with the sign-in, however often the page for the password is sent", async () => {
	const { question, asked, send } = setUp();
	const names = () =>
		asked.map((it) => (it as { typed: typeof typed }).typed.userName);
	/** Sends the page for the password, and says for whom the desk has asked since. */
	const sendPassword = async () => {
		const before = asked.length;
		send({ userName: "", password: "typed secret" });
		await until(() => asked.length > before);
		return new Set(names().slice(before));
	};
	send({ userName: "new.person", password: "" });
	send({ userName: "", password: "typed secret" });
	expect(await sendPassword()).toEqual(new Set(["new.person"]));
	// Also after they said no, on a page that asks for the password once more.
	await (await question()).answer({ type: "notNow" });
	expect(await sendPassword()).toEqual(new Set(["new.person"]));
	// Later nobody knows any more who it is.
	later(6 * MINUTE_MS);
	expect(await sendPassword()).toEqual(new Set([""]));
});

test("on the way over another website it waits, and what fails can be tried again", async () => {
	const { state, desk, question, send } = setUp();
	state.answer = { type: "elsewhere" };
	send(typed);
	await wait();
	expect(desk.questionFor(7)).toBeUndefined();
	state.answer = { type: "locked" };
	await question("saveLocked");
	state.answer = NEW;
	const asked = await question("save");
	const wrong = asked.answer({ type: "save", place: 9 });
	await expect(wrong).rejects.toThrow();
	expect(desk.questionFor(7)).toBe(asked);
});

test("junk from a page is no login", async () => {
	const { asked, send } = setUp();
	for (const junk of [
		null,
		{},
		{ userName: 1, password: "x" },
		{ userName: "", password: "" },
		{ userName: "mira", password: "x".repeat(2_000) },
	])
		send(junk);
	await wait();
	expect(asked).toEqual([]);
});

test("how long Core looks says nothing about what is saved", async () => {
	const quick = setUp({ saidAfterMs: 60 });
	quick.send(typed);
	await wait(50);
	expect(quick.shownIn).toEqual([]);
	await until(() => quick.shownIn.length);

	// The time counts from the question to Core, so the page does not wait longer when Core is slow.
	const slow = setUp({ saidAfterMs: 60 });
	let answer = () => {};
	slow.state.looks = new Promise((resolve) => {
		answer = resolve;
	});
	slow.send(typed);
	await until(() => slow.asked.length);
	await wait(70);
	expect(slow.shownIn).toEqual([]);
	answer();
	await wait(0);
	expect(slow.shownIn).toEqual([7]);
});

test("a Team Vault with one member still needs a decision", async () => {
	const { state, send, question, done } = setUp();
	state.answer = { ...NEW, vaultId: "team" };
	state.vaults = VAULTS.map((v) => ({ ...v, members: [{}] }));
	state.made = [{ password: typed.password, website: origin }];
	send(typed);
	expect((await question()).content.type).toBe("save");
	expect(done).toEqual([]);
});

test("reloading the same address invalidates an inline save choice", async () => {
	const { state, send, question, done } = setUp();
	state.documentId = "first";
	send(typed);
	const offer = await question();
	state.documentId = "replacement";
	await expect(offer.answer({ type: "save", place: 0 })).rejects.toThrow();
	expect(done).toEqual([]);
});

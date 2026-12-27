import { expect, test } from "bun:test";
import { createRuntimeClient } from "@bittery/client-runtime/client";
import type {
	BrowserAction,
	BrowserAnswer,
} from "@bittery/client-runtime/protocol";
import type { State } from "../../src/runtime/app-link";
import { createPanel } from "../../src/runtime/panel";
import { until } from "../until";

const state: State = {
	type: "state",
	approved: true,
	accounts: [{ accountId: "home", label: "Mira" }],
	epoch: "one",
	colors: "system",
	biometrics: false,
};
const guard = {
	itemId: "shop",
	vaultId: "personal",
	contentId: "this version",
};
const rows: BrowserAnswer = {
	type: "rows",
	hits: ["shop"],
	logins: { logins: [] },
	vaults: [],
	rows: [
		{
			guard,
			usedAt: null,
			address: "https://shop.example",
			username: "mira",
			item: {
				title: "Shop",
				category: "login",
				itemId: "shop",
				vaultId: "personal",
				favorite: false,
				status: "authoritative",
				steps: ["username", "password"],
			},
		},
	],
};
test("a popup asks for a display row, then the one value chosen. Access ends with the connection", async () => {
	const actions: BrowserAction[] = [];
	const { transport } = createPanel(state, async (id, action) => {
		expect(id).toBe("home");
		actions.push(action);
		if (action.type === "browse") return rows;
		if (action.type === "readItemValue")
			return { type: "itemValueRead", value: "chosen" };
		return { type: "refused" };
	});
	let visible = "";
	await transport.observe(
		"items",
		JSON.stringify({ type: "items", accountId: "home" }),
		(text) => {
			visible = text;
		},
	);
	expect(visible).toContain("Shop");
	expect(visible).not.toContain("chosen");
	expect(actions.map((action) => action.type)).toEqual(["browse"]);
	const client = createRuntimeClient({ transport });
	const input = {
		itemId: "shop",
		accountId: "home",
		step: "password" as const,
	};
	expect(await client.readItemValue(input)).toBe("chosen");
	expect(actions.at(-1)).toEqual({
		type: "readItemValue",
		step: "password",
		guard,
	});
	await transport.close();
	await expect(client.readItemValue(input)).rejects.toThrow();
	expect(actions).toHaveLength(2);
});
test("a request for a different Account, key, Session or arbitrary URL never reaches Desktop", async () => {
	const actions: BrowserAction[] = [];
	const { transport } = createPanel(state, async (_, action) => {
		actions.push(action);
		return { type: "refused" };
	});
	for (const q of [
		{ type: "readMadePasswords", accountId: "work" },
		{ type: "itemTotpKey", accountId: "home", itemId: "shop" },
		{ type: "signIn", accountId: "home" },
		{ type: "http", url: "https://invalid.example" },
	]) {
		await expect(transport.request("1", JSON.stringify(q))).rejects.toThrow();
	}
	expect(actions).toEqual([]);
});

test("the popup can turn off locally cached icons for just this Account without contacting Desktop", async () => {
	const values = new Map<string, string>();
	const preferences = {
		getItem: (key: string) => values.get(key) ?? null,
		setItem: (key: string, value: string) => {
			values.set(key, value);
		},
	};
	const actions: BrowserAction[] = [];
	const open = async () => {
		const { transport } = createPanel(
			{
				...state,
				accounts: [...state.accounts, { accountId: "work", label: "Work" }],
			},
			async (_, action) => {
				actions.push(action);
				return { type: "refused" };
			},
			preferences,
		);
		let hidden: boolean[] = [];
		await transport.observe(
			"status",
			JSON.stringify({ type: "runtimeStatus" }),
			(json) => {
				hidden = JSON.parse(json).value.accounts.map(
					(a: { hidesWebsiteIcons: boolean }) => a.hidesWebsiteIcons,
				);
			},
		);
		return {
			client: createRuntimeClient({ transport }),
			hidden: () => hidden,
			transport,
		};
	};
	const first = await open();
	expect(first.hidden()).toEqual([false, false]);
	await first.client.setWebsiteIcons("home", false);
	expect(first.hidden()).toEqual([true, false]);
	await first.transport.close();
	const next = await open();
	expect(next.hidden()).toEqual([true, false]);
	await next.transport.close();
	expect(actions).toEqual([]);
});

test("an exact shortcut choice is bound to the returned version even after another browse", async () => {
	const entry = {
		accountId: "home",
		vaultId: "personal",
		itemId: "shop",
		title: "Shop",
		userName: "mira",
		vaultName: "Home",
		address: "https://shop.example",
		isExact: true,
		losesEncryption: false,
		otherPeople: 0,
		canAddAddress: true,
	};
	const actions: BrowserAction[] = [];
	const { transport, browse } = createPanel(state, async (_, action) => {
		actions.push(action);
		if (action.type === "browse")
			return actions.length === 1
				? { ...rows, logins: { logins: [entry] } }
				: { ...rows, rows: [] };
		return { type: "filledIn", values: [], hasMore: false };
	});
	const client = createRuntimeClient({ transport });
	const { logins } = await client.findLogins(entry.address);
	expect(logins[0]).toMatchObject({ guard });
	await browse("home");
	const chosen = {
		accountId: "home",
		itemId: "shop",
		address: entry.address,
		guard: (logins[0] as typeof entry & { guard: typeof guard }).guard,
		isForeign: false,
		wanted: ["password" as const],
		place: "7",
	};
	await client.fillIn(chosen);
	expect(actions.at(-1)).toMatchObject({ type: "fillFields", guard });
	await transport.close();
});

test("matching Account labels stay distinct without disclosing a Server URL", async () => {
	const { transport } = createPanel(
		{
			...state,
			accounts: ["one", "two"].map((accountId) => ({
				accountId,
				label: "same@example.com",
			})),
		},
		async () => ({ type: "refused" }),
	);
	let names: string[] = [];
	await transport.observe(
		"status",
		JSON.stringify({ type: "runtimeStatus" }),
		(json) => {
			names = JSON.parse(json).value.accounts.map(
				(a: { displayIdentity: { email: string } }) => a.displayIdentity.email,
			);
		},
	);
	expect(names).toHaveLength(2);
	expect(names[0]).not.toBe(names[1]);
	await transport.close();
});

test("a background refresh does not remove a search hit outside the recent rows", async () => {
	const { transport, browse } = createPanel(state, async (_, action) => {
		if (action.type !== "browse") throw new Error("expected browse");
		return action.query === "shop" ? rows : { ...rows, hits: [], rows: [] };
	});
	let latest = "";
	await transport.observe(
		"items",
		JSON.stringify({ type: "items", accountId: "home" }),
		(value) => {
			latest = value;
		},
	);
	await transport.request(
		"search",
		JSON.stringify({ type: "searchWindow", accountId: "home", query: "shop" }),
	);
	expect(latest).toContain("Shop");
	await browse("home");
	expect(latest).toContain("Shop");
	await transport.close();
});

test("the popup keeps a search and reports Desktop contact changes within the same connection", async () => {
	const connected = { ...state };
	const panel = createPanel(connected, async () => rows);
	const client = createRuntimeClient({ transport: panel.transport });
	const session = client.session();
	const stop = session.subscribe(() => {});
	await until(() => session.getSnapshot().accountId === "home");
	const offline = { completeAt: "2026-12-27T18:00:00Z" };
	const changed = {
		...state,
		accounts: [{ ...state.accounts[0], accountId: "home", offline }],
	};
	expect(panel.refreshContact({ ...changed, epoch: "other" })).toBe(false);
	expect(session.getSnapshot().offline).toBeNull();
	expect(panel.refreshContact(changed)).toBe(true);
	await until(() => session.getSnapshot().offline);
	expect(session.getSnapshot().offline).toEqual(offline);
	panel.refreshContact(state);
	await until(() => !session.getSnapshot().offline);
	stop();
	await panel.transport.close();
});

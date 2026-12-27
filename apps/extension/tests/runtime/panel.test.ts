import { expect, test } from "bun:test";
import { createRuntimeClient } from "@bittery/client-runtime/client";
import type {
	BrowserAction,
	BrowserAnswer,
} from "@bittery/client-runtime/protocol";
import type { State } from "../../src/runtime/app-link";
import { createPanel } from "../../src/runtime/panel";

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

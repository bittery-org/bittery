import { expect, test } from "bun:test";
import type { Item } from "../items/items-provider";
import { contentOf } from "./share-preview";

test("the preview shows what is in the link, and nothing that stays here", () => {
	const item = {
		id: "item",
		vaultId: "vault",
		category: "login",
		title: "Netflix",
		username: "lena",
		password: "secret",
		tags: ["Freizeit"],
		passwordHistory: [{ password: "old", changedAt: "2026-01-01" }],
		totpSecret: "JBSW",
		totpIssuer: "Netflix",
	} as unknown as Item;
	const shown = (hasCode: boolean) =>
		JSON.parse(JSON.stringify(contentOf(item, hasCode)));
	const login = {
		category: "login",
		title: "Netflix",
		username: "lena",
		password: "secret",
	};
	expect(shown(false)).toEqual(login);
	expect(shown(true)).toEqual({
		...login,
		totpSecret: "JBSW",
		totpIssuer: "Netflix",
	});
});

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

test("a key in a field of its own is in the preview only with the code", () => {
	const item = {
		category: "login",
		title: "Shop",
		customFields: [
			{ label: "Customer", value: "4711" },
			{ label: "Second", value: " OTPAUTH://totp/Shop?secret=JBSW" },
			{ label: "Game", value: "steam://JBSW" },
		],
	} as unknown as Item;
	const labels = (hasCode: boolean) =>
		contentOf(item, hasCode).customFields?.map(({ label }) => label);
	expect(labels(false)).toEqual(["Customer"]);
	expect(labels(true)).toEqual(["Customer", "Second", "Game"]);
});

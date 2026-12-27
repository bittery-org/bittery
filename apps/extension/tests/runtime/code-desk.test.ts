import { expect, test } from "bun:test";
import type {
	LoginForPage,
	RuntimeClient,
} from "@bittery/client-runtime/client";
import { readCode, targetsFor } from "../../src/runtime/code-desk";

const item = (itemId: string, more = {}) => ({
	itemId,
	vaultId: "home",
	data: { category: "login", data: { title: "Cloud", username: itemId } },
	...more,
});
const found = (itemId: string, isExact = true) =>
	({ accountId: "a", itemId, isExact }) as LoginForPage;

const clientWith = (items: object[]) =>
	({
		session: () => ({
			getSnapshot: () => ({
				accounts: [
					{ accountId: "a", displayIdentity: { email: "a@x.example" } },
				],
			}),
		}),
		items: () => ({
			subscribe: () => () => {},
			getSnapshot: () => ({
				state: "ready",
				value: {
					items,
					vaults: [
						{ vaultId: "home", name: "Private", role: "owner", members: [{}] },
						{ vaultId: "work", name: "Work", role: "read-only", members: [] },
					],
				},
			}),
		}),
		readTotpLink: async (link: string) =>
			link.startsWith("otpauth:") ? { accountName: "Karla" } : null,
	}) as unknown as RuntimeClient;

test("only a login that somebody may change gets codes, and none that has some", async () => {
	const own = [item("mira"), item("karla", { vaultId: "work" })];
	const names = async (items: object[], ...logins: LoginForPage[]) =>
		(await targetsFor(clientWith(items), logins)).map((it) => it.userName);
	expect(await names(own, found("mira"), found("karla"))).toEqual(["mira"]);
	expect(await names(own, found("mira", false))).toEqual([]);
	const withCode = [item("mira"), item("karla", { hasTotp: true })];
	expect(await names(withCode, found("mira"), found("karla"))).toEqual([]);
});

test("the page names the login, and what is no code for that is not taken", async () => {
	const client = clientWith([item("mira"), item("karla")]);
	const targets = await targetsFor(client, [found("mira"), found("karla")]);
	const read = (text: string | null, among = targets) =>
		readCode(client, "a picture", among, async () => text);
	const link = "otpauth://totp/Cloud:Karla?secret=GEZDGNBV";
	expect(await read(link)).toEqual({
		link,
		step: { type: "confirm", chosen: 1 },
	});
	// The same name twice says nothing.
	const twins = [targets[1], { ...targets[1], itemId: "other" }];
	expect((await read(link, twins as typeof targets))?.step).toEqual({
		type: "confirm",
		chosen: null,
	});
	// A single one is meant, whatever the website calls it.
	expect((await read(link, targets.slice(0, 1)))?.step).toEqual({
		type: "confirm",
		chosen: 0,
	});
	expect(await read("https://leine-bank.example")).toBeNull();
	expect(await read(null)).toBeNull();
	expect(await readCode(client, null, targets)).toBeNull();
});

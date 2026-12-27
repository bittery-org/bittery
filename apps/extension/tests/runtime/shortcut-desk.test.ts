import { expect, test } from "bun:test";
import type { RuntimeClient } from "@bittery/client-runtime/client";
import { createShortcutDesk } from "../../src/runtime/shortcut-desk";
import type { Shortcut } from "../../src/runtime/shortcut-messages";
import { listenToShortcuts } from "../../src/runtime/shortcuts";

const origin = "https://leine-bank.example";

test("a shortcut cannot cross a reconnect while the browser wakes the UI", async () => {
	const tab = { active: true, id: 7, url: origin };
	let command = (_command: string, _tab: typeof tab) => {};
	const opened: string[] = [];
	const ignore = { addListener() {} };
	Object.assign(globalThis, {
		chrome: {
			commands: {
				onCommand: {
					addListener: (run: typeof command) => {
						command = run;
					},
				},
			},
			contextMenus: { onClicked: ignore },
			webNavigation: {
				getFrame: async () => ({ documentId: "doc", url: origin }),
			},
			runtime: {
				onInstalled: ignore,
				connect: ({ name }: { name: string }) => ({
					postMessage: () => opened.push(name),
				}),
			},
		},
	});
	let epoch = "old";
	listenToShortcuts(
		async () => {
			epoch = "new";
		},
		() => epoch,
	);
	command("fill-in", tab);
	await Bun.sleep(0);
	expect(opened).toEqual([]);
	command("fill-in", tab);
	await Bun.sleep(0);
	expect(opened).toEqual(["bittery:shortcut:new"]);
});

const login = (itemId: string, losesEncryption = false, isExact = true) => ({
	accountId: "a",
	itemId,
	isExact,
	losesEncryption,
});

async function press(
	shortcut: Shortcut,
	{
		logins = [login("bank")],
		address = `${origin}/login?token=secret`,
		access = "unlocked",
		hasField = true,
		hasCode = true,
		more = {},
	}: {
		logins?: ReturnType<typeof login>[];
		address?: string;
		access?: string;
		hasField?: boolean;
		hasCode?: boolean;
		more?: object;
	} = {},
) {
	const did: unknown[] = [];
	const client = {
		session: () => ({
			getSnapshot: () => ({ accounts: [{ accountId: "a", access }] }),
		}),
		findLogins: async () => ({ logins, ...more }),
		items: () => ({
			subscribe: () => () => {},
			getSnapshot: () => ({
				state: "ready",
				value: {
					vaults: [{ vaultId: "home", name: "Private", members: [{}] }],
					items: logins.map(({ itemId }) => ({
						itemId,
						vaultId: "home",
						hasTotp: hasCode,
						data: { category: "login", data: { title: itemId } },
					})),
				},
			}),
		}),
	} as unknown as RuntimeClient;
	const desk = createShortcutDesk(client, {
		allow: ({ itemId, origin, only }) =>
			did.push(`allow ${itemId} ${origin}${only ? ` ${only}` : ""}`),
		tellPage: async (_tabId, { how }) => {
			did.push(how);
			return hasField;
		},
		openWindow: async () => did.push("window") > 0,
	});
	desk.serveBrowser({
		disconnect: () => {},
		onMessage: {
			addListener: (say: (it: unknown) => void) =>
				say({ shortcut, tabId: 7, address }),
		},
	} as unknown as chrome.runtime.Port);
	await new Promise((resolve) => setTimeout(resolve, 2));
	return did;
}

test("the keys take the login that was used last, and a single value asks whose it is", async () => {
	const two = { logins: [login("last"), login("other")] };
	const allowed = `allow last ${origin}`;
	expect(await press("login", two)).toEqual([allowed, "fill"]);
	expect(await press("password", two)).toEqual(["list"]);
	expect(await press("password")).toEqual([
		`allow bank ${origin} password`,
		"fill",
	]);
	expect(await press("oneTimeCode")).toEqual([
		`allow bank ${origin} oneTimeCode`,
		"fill",
	]);
	// The list offers to set them up.
	expect(await press("oneTimeCode", { hasCode: false })).toEqual(["list"]);
});

test("whatever needs a word first only opens the list", async () => {
	for (const page of [
		{ access: "locked" },
		{ logins: [login("bank", true)] },
		// It was saved for another address of the same domain.
		{ logins: [login("bank", false, false)] },
		{ address: "http://leine-bank.example/login" },
	])
		for (const shortcut of ["login", "password"] as const)
			expect({ page, did: await press(shortcut, page) }).toEqual({
				page,
				did: ["list"],
			});
	// Nobody has a new password before they have seen how long it is.
	expect(await press("newPassword")).toEqual(["list"]);
});

test("without a login or a field the window opens", async () => {
	const similar = { login: login("bank"), isSuspicious: true };
	// The page hears nothing of a login that belongs to another one.
	for (const more of [{}, { similar }, { sameHost: [login("nas")] }])
		expect(await press("login", { logins: [], more })).toEqual(["window"]);
	const plain = { address: "http://leine-bank.example/join" };
	expect(await press("newPassword", plain)).toEqual(["window"]);
	expect(await press("login", { hasField: false })).toEqual([
		`allow bank ${origin}`,
		"fill",
		"window",
	]);
	const locked = { access: "locked", hasField: false };
	expect(await press("password", locked)).toEqual(["list", "window"]);
});

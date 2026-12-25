import { expect, test } from "bun:test";
import { ItemsProvider, PlatformProvider } from "@bittery/app/for-extension";
import { login, openAccounts, vault } from "@bittery/app/testing";
import type { LoginForPage } from "@bittery/client-runtime/client";
import type { ComponentProps } from "react";
import { Home } from "../../src/window/home";

type Page = NonNullable<ComponentProps<typeof Home>["page"]>;

const found = (itemId: string, more: Partial<LoginForPage> = {}) => ({
	accountId: "home",
	itemId,
	title: itemId,
	userName: "mira",
	vaultId: "private",
	vaultName: "private",
	address: "http://nas.home:5000",
	isExact: true,
	losesEncryption: false,
	canAddAddress: true,
	otherPeople: 0,
	...more,
});
const over = (logins: Partial<Page["found"]>): Page => ({
	tabId: 7,
	address: "http://nas.home:8080/login",
	host: "nas.home:8080",
	kinds: ["login"],
	values: {},
	unclear: null,
	takesNew: false,
	hasEncryption: false,
	serverWaits: false,
	found: { logins: [], similar: null, sameHost: [], ...logins },
});

async function open(page: Page | null, ...others: string[]) {
	const account = await openAccounts("home", ...others);
	const nothing = () => {};
	const { container, unmount } = account.render(
		<PlatformProvider
			platform={{
				serverUrl: "https://home.example.test",
				onNewAddress: nothing,
				publicApi: () => {
					throw new Error("nobody asks the Server");
				},
				invitationUrl: String,
				openFile: async () => {},
				onLogOut: nothing,
			}}
		>
			<ItemsProvider>
				<Home
					name="Mira"
					page={page}
					onNew={nothing}
					onEdit={nothing}
					onMakePassword={nothing}
					onSettings={nothing}
					onAddAccount={nothing}
				/>
			</ItemsProvider>
		</PlatformProvider>,
	);
	return { ...account, container, unmount };
}

/** With an open Account, whose Items somebody has used before. */
async function show(page: Page | null, ...others: string[]) {
	const { container, unmount, ...account } = await open(page, ...others);
	const items = ["Photos", "Printer", "Bank"];
	const usedAt = "2026-12-24T10:00:00Z";
	await account.show(
		[vault("private")],
		items.map((it) => login(it, "private", { username: "mira" })),
		"home",
		Object.fromEntries(items.map((it) => [it, usedAt])),
	);
	const text = container.textContent ?? "";
	const rows = [...container.querySelectorAll("[data-testid=window-entry]")];
	unmount();
	return { text, count: rows.length };
}

test("the window shows each entry once, whatever page is below it", async () => {
	const pages = {
		none: null,
		"with nothing": over({}),
		"with a login": over({ logins: [found("Bank")] }),
		"with another service": over({ sameHost: [found("Photos")] }),
		"with a similar address": over({
			similar: { isSuspicious: true, login: found("Bank") },
		}),
	};
	for (const [name, page] of Object.entries(pages)) {
		const { text, count } = await show(page);
		expect({ name, count }).toEqual({ name, count: 3 });
		for (const title of ["Photos", "Printer", "Bank"])
			expect(text).toContain(title);
	}
	const { text } = await show(pages["with another service"]);
	expect(text).toContain("another service on this device");
	expect(text.indexOf("Photos")).toBeLessThan(text.indexOf("Printer"));
});

test("a login that two open Accounts have stands there once, with the way to the other one", async () => {
	const both = [found("Bank", { accountId: "work" }), found("Bank")];
	const { text, count } = await show(over({ logins: both }), "work");
	expect(count).toBe(3);
	expect(text).toContain("Also in ada@example.test, work.example.test");
});

test("the window says by itself when the Server is away, and what that means for what it shows", async () => {
	const { container, unmount, ...account } = await open(null);
	await account.show([vault("private")], []);
	const text = () => container.textContent;
	expect(text()).toContain("Nothing saved yet");
	// This Device never had everything, so an empty list says nothing about the Account.
	await account.goOffline(null);
	expect(text()).toContain("Offline, and nothing is loaded here yet");
	expect(text()).not.toContain("Nothing saved yet");
	await account.goOffline("2026-12-24T10:00:00Z");
	expect(text()).toContain("What you change is sent later.");
	expect(text()).toContain("Nothing saved yet");
	unmount();
});

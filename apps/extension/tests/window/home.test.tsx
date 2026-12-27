import { expect, test } from "bun:test";
import {
	goOnAfter,
	ItemsProvider,
	PlatformProvider,
} from "@bittery/app/for-extension";
import {
	cleanup,
	fireEvent,
	login,
	openAccounts,
	screen,
	vault,
} from "@bittery/app/testing";
import type { LoginForPage } from "@bittery/client-runtime/client";
import { setHostClipboard } from "@bittery/ui";
import type { ComponentProps } from "react";
import { WindowContext } from "../../src/window/app";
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
	// Nobody has just copied something.
	goOnAfter(null);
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
			<WindowContext.Provider
				value={{
					request: async () => ({
						json: JSON.stringify({
							value: { type: "loginEditor", data: { title: "Bakery" } },
						}),
					}),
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
			</WindowContext.Provider>
		</PlatformProvider>,
	);
	return { ...account, container, unmount };
}

/** With an open Account, whose Items somebody has used before. */
async function openUsed(page: Page | null, ...others: string[]) {
	const account = await open(page, ...others);
	const items = ["Photos", "Printer", "Bank"];
	const usedAt = "2026-12-24T10:00:00Z";
	await account.show(
		[vault("private")],
		items.map((it) =>
			login(it, "private", { username: "mira", password: `of ${it}` }),
		),
		"home",
		Object.fromEntries(items.map((it) => [it, usedAt])),
	);
	return account;
}

async function show(page: Page | null, ...others: string[]) {
	const { container, unmount } = await openUsed(page, ...others);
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

test("the copy keys mean the entry that is marked, not another one that is open", async () => {
	const copied: string[] = [];
	setHostClipboard(async ({ text }) => {
		copied.push(text);
	});
	const account = await openUsed(null);
	const field = screen.getByRole("combobox");
	const press = async (key: object) => {
		fireEvent.keyDown(document.activeElement ?? field, key);
		await account.settled();
	};
	const copyPassword = () =>
		press({ key: "c", code: "KeyC", metaKey: true, shiftKey: true });
	const marked = () =>
		document
			.getElementById(field.getAttribute("aria-activedescendant") ?? "")
			?.getAttribute("aria-label")
			?.split(",")[0];

	field.focus();
	await press({ key: "ArrowDown" });
	await press({ key: "Enter" });
	await copyPassword();
	expect(copied).toEqual([`of ${marked()}`]);

	await press({ key: "ArrowDown" });
	await copyPassword();
	expect(copied).toHaveLength(2);
	expect(copied[1]).toBe(`of ${marked()}`);
	expect(copied[1]).not.toBe(copied[0]);

	// With the pointer somebody opens the first one again.
	const [first] = screen.getAllByRole("button", { expanded: true });
	fireEvent.click(first as HTMLElement);
	fireEvent.click(first as HTMLElement);
	await account.settled();
	await copyPassword();
	expect(copied[2]).toBe(copied[0]);
	cleanup();
	await account.runtime.close();
});

test("on a page without encryption Enter leads to the warning and never fills in by itself", async () => {
	const account = await openUsed({
		...over({ logins: [found("Bank", { losesEncryption: true })] }),
		kinds: ["login"],
		values: { login: ["userName", "password"] } as never,
	});
	const field = screen.getByRole("combobox");
	field.focus();
	// The only login of the page is open already, although nobody has chosen it.
	const [row] = screen.getAllByRole("row", { expanded: true });
	expect(row?.getAttribute("aria-label")).toContain("Bank");
	const warning = document.getElementById(
		row?.getAttribute("aria-describedby") ?? "",
	);
	expect(warning?.getAttribute("aria-label")).toBe(
		"This page is not encrypted",
	);
	const sent = account.transport.calls.length;
	fireEvent.keyDown(field, { key: "Enter", repeat: true });
	expect(document.activeElement).toBe(field);
	fireEvent.keyDown(field, { key: "Enter" });
	expect(document.activeElement?.textContent).toBe("Fill in");
	// Somebody reads it before they come to the button.
	const { DOCUMENT_POSITION_FOLLOWING: after } = Node;
	const alert = screen.getByRole("alert");
	const place = alert.compareDocumentPosition(
		field.ownerDocument.activeElement as Node,
	);
	expect(place & after).toBe(after);
	expect(account.transport.calls).toHaveLength(sent);
	cleanup();
	await account.runtime.close();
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
	expect(text()).toContain("Your changes will be sent later.");
	expect(text()).toContain("Nothing saved yet");
	unmount();
});

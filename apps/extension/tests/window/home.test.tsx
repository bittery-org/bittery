import { expect, test } from "bun:test";
import { ItemsProvider, PlatformProvider } from "@bittery/app/for-extension";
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

/** With an open Account, whose Items somebody has used before. */
async function open(page: Page | null) {
	const account = await openAccounts("home");
	const nothing = () => {};
	const { container } = account.render(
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
	return { account, container };
}

async function show(page: Page | null) {
	const { container } = await open(page);
	const text = container.textContent ?? "";
	const rows = [...container.querySelectorAll("[data-testid=window-entry]")];
	cleanup();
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
	const { account } = await open(null);
	const field = screen.getByRole("combobox");
	const press = async (key: object) => {
		fireEvent.keyDown(document.activeElement ?? field, key);
		await account.settled();
	};
	const copyPassword = () =>
		press({ key: "c", code: "KeyC", metaKey: true, shiftKey: true });
	const marked = () =>
		document.getElementById(field.getAttribute("aria-activedescendant") ?? "")
			?.textContent;

	field.focus();
	await press({ key: "ArrowDown" });
	await press({ key: "Enter" });
	await copyPassword();
	expect(copied).toEqual([`of ${marked()?.replace(/private.*/, "")}`]);

	await press({ key: "ArrowDown" });
	await copyPassword();
	expect(copied).toHaveLength(2);
	expect(copied[1]).toBe(`of ${marked()?.replace(/private.*/, "")}`);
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

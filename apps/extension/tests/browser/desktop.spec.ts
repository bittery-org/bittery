import { mkdirSync, mkdtempSync, rmSync, writeFileSync } from "node:fs";
import path from "node:path";
import { localeStorageKey } from "@bittery/i18n";
import { wholeAddress } from "@bittery/shared/server-address";
import {
	type BrowserContext,
	chromium,
	expect,
	type Page,
	test,
} from "@playwright/test";
import { E2E_DOOR_KEY } from "../../../web/tests/fixtures/door";
import { browserData, buildDesktopApp, DesktopApp } from "./desktop-app";
import { serverAddress, startServer } from "./extension";
import { BUILT_EXTENSION } from "./vite.config";
import { openWebsite, type Website } from "./website";

test.describe.configure({ mode: "serial" });
let browser: BrowserContext;
let helper: Page;
let page: Page;
let home: string;
let app: DesktopApp;
let website: Website;
let server: string;
let stop: (() => Promise<void>) | undefined;
let start: () => DesktopApp;
const expectApp = (said: string) =>
	expect.poll(() => app.said, { timeout: 45_000 }).toContain(said);
const ask = async (order: string, said = "open") => {
	app.said.length = 0;
	app.tell(order);
	await expectApp(`${order}: ${said}`);
};
const shortcut = () =>
	browser.serviceWorkers()[0]?.evaluate(async () => {
		const [tab] = await chrome.tabs.query({
			active: true,
			lastFocusedWindow: true,
		});
		const { onCommand } = chrome.commands as unknown as {
			onCommand: { dispatch(command: string, tab?: chrome.tabs.Tab): void };
		};
		onCommand.dispatch("fill-in", tab);
	});
const popups = () =>
	helper.evaluate(() => chrome.extension.getViews({ type: "popup" }).length);
/**
 * After a popup or a prompt has closed, Chrome can be left without an active window, and then none opens. An attempt
 * that fails may still have opened one.
 */
const open = async () => {
	// The page can see a fill before Chrome has closed the old popup.
	await expect.poll(popups).toBe(0);
	await expect(async () => {
		if ((await popups()) > 0) return;
		try {
			await helper.evaluate(() => chrome.action.openPopup());
		} catch (error) {
			await page.bringToFront();
			throw error;
		}
	}).toPass({ timeout: 10_000 });
};
const close = async () => {
	await helper.evaluate(() =>
		chrome.extension.getViews({ type: "popup" })[0]?.close(),
	);
	await expect.poll(popups).toBe(0);
	await page.bringToFront();
};
const text = () =>
	helper.evaluate(
		() =>
			chrome.extension.getViews({ type: "popup" })[0]?.document.body
				?.textContent ?? "",
	);
const click = async (name: string) => {
	await expect
		.poll(
			() =>
				helper.evaluate((name) => {
					const [view] = chrome.extension.getViews({ type: "popup" });
					const buttons = [
						...(view?.document.querySelectorAll(
							'button:enabled,[role="menuitem"],[role="switch"]:not([aria-disabled="true"])',
						) ?? []),
					];
					const button = buttons
						.filter((it) => it.checkVisibility())
						.find(
							(it) =>
								it.textContent?.includes(name) ||
								it.getAttribute("aria-label") === name,
						) as HTMLButtonElement | undefined;
					button?.click();
					return button ? "clicked" : buttons.map((it) => it.textContent);
				}, name),
			{ message: `Click ${name}` },
		)
		.toBe("clicked");
};
const card = () => page.frames().find((it) => it.url().endsWith("/list.html"));
const cardText = async () =>
	(await card()
		?.locator("body")
		.innerText()
		.catch(() => "")) ?? "";
async function answerCard(name: string) {
	const button = card()?.getByRole("button", { name, exact: true });
	if (!button) throw new Error("Missing inline prompt");
	await button.hover();
	await page.waitForTimeout(800);
	await button.click();
}
const selectRow = async (name: string) => {
	await expect
		.poll(() =>
			helper.evaluate((name) => {
				const [view] = chrome.extension.getViews({ type: "popup" });
				const row = [
					...(view?.document.querySelectorAll<HTMLElement>(
						"[data-testid=window-entry]",
					) ?? []),
				].find((el) => el.textContent?.includes(name));
				if (!row) return false;
				if (row.getAttribute("aria-expanded") !== "true")
					row
						.querySelector<HTMLButtonElement>("button[aria-expanded]")
						?.click();
				return true;
			}, name),
		)
		.toBe(true);
};
test.beforeAll(async () => {
	test.setTimeout(900_000);
	const cache = path.dirname(BUILT_EXTENSION);
	mkdirSync(cache, { recursive: true });
	home = mkdtempSync(path.join(cache, "desktop-"));
	const program = buildDesktopApp(home);
	website = await openWebsite();
	server = await serverAddress();
	stop = await startServer(server, home);
	const profile = browserData(home);
	mkdirSync(profile, { recursive: true });
	start = () =>
		new DesktopApp(program, home, {
			serverUrl: wholeAddress(server, E2E_DOOR_KEY),
			email: "frieda@example.com",
			masterPassword: "correct horse battery staple",
			website: website.url,
		});
	app = start();
	await expectApp("ready");
	writeFileSync(
		path.join(BUILT_EXTENSION, "helper.html"),
		"<!doctype html><title>Test helper</title>",
	);
	browser = await chromium.launchPersistentContext(profile, {
		channel: "chromium",
		locale: "en-US",
		args: [
			`--disable-extensions-except=${BUILT_EXTENSION}`,
			`--load-extension=${BUILT_EXTENSION}`,
		],
	});
	await browser.route(`${server}/**`, (route) => route.abort());
	const [worker = await browser.waitForEvent("serviceworker")] =
		browser.serviceWorkers();
	helper = await browser.newPage();
	await helper.goto(new URL("/helper.html", worker.url()).href);
	await helper.evaluate(
		(key) => localStorage.setItem(key, "en"),
		localeStorageKey,
	);
	page = await browser.newPage();
	await page.goto(`${website.url}login`);
	await page.bringToFront();
});
test.afterAll(async () => {
	await app?.kill();
	await browser?.close();
	website?.close();
	await stop?.();
	if (home) rmSync(home, { recursive: true, force: true });
});
test("a fresh profile approves and fills from Desktop while the private Server is down", async () => {
	expect(
		await helper.evaluate(
			(url) =>
				fetch(`${url}/healthz`).then(
					() => true,
					() => false,
				),
			server,
		),
	).toBe(false);
	await stop?.();
	stop = undefined;
	await open();
	await expect.poll(text).toContain("Connect to the desktop app");
	expect(await text()).not.toContain("Private bank");
	await click("Connect to the desktop app");
	await ask("no");
	await expect.poll(text).toContain("has not shared anything");
	expect(await text()).not.toContain("Private bank");
	await ask("settings");
	await click("Connect to the desktop app");
	await ask("yes");
	await expect.poll(text).toContain("Private bank");
	await ask("close-window");
	expect(await text()).not.toContain("never-shown");
	await click("Fill in");
	await expect(page.locator("[name=user]")).toHaveValue("frieda");
	await expect(page.locator("[name=password]")).toHaveValue("never-shown");
});

const typeIn = async (query: string, selector = "input[role=combobox]") => {
	await expect
		.poll(() =>
			helper.evaluate(
				({ query, selector }) => {
					const [view] = chrome.extension.getViews({ type: "popup" });
					const input =
						view?.document.querySelector<HTMLInputElement>(selector);
					if (!input || !view) return false;
					Object.getOwnPropertyDescriptor(
						Object.getPrototypeOf(input),
						"value",
					)?.set?.call(input, query);
					const event = view.document.createEvent("Event");
					event.initEvent("input", true, true);
					input.dispatchEvent(event);
					return true;
				},
				{ query, selector },
			),
		)
		.toBe(true);
};
test("the popup searches Desktop without showing passwords and can make a password", async () => {
	await page.goto(`${website.url}join`);
	await open();
	await expect.poll(text).toContain("Make a password");
	await typeIn("Personal");
	await expect.poll(text).toContain("Vault, 18 items");
	await click("Personal");
	await expect.poll(text).toContain("Library");
	await typeIn("Library");
	await expect.poll(text).toContain("Library");
	expect(await text()).not.toContain("outside-the-page");
	await selectRow("Library");
	await click("Show Password");
	await expect.poll(text).toContain("outside-the-page");
	await click("Hide Password");
	await expect.poll(text).not.toContain("outside-the-page");
	await click("Make a password");
	await click("Use on the page");
	await expect(page.locator("[name=password]")).not.toHaveValue("");
	expect(await page.locator("[name=again]").inputValue()).toBe(
		await page.locator("[name=password]").inputValue(),
	);
});

test("the popup keeps the website icon setting for this browser while Desktop is offline", async () => {
	await page.goto(website.url);
	await open();
	const settings = async () => {
		await click("frieda@example.com, account and settings");
		await click("Settings");
		await expect.poll(text).toContain("Load icons of websites");
	};
	const enabled = () =>
		helper.evaluate(() =>
			chrome.extension
				.getViews({ type: "popup" })[0]
				?.document.querySelector('[data-testid="website-icons"]')
				?.getAttribute("aria-checked"),
		);
	await settings();
	await expect.poll(enabled).toBe("true");
	await click("Load icons of websites");
	await expect.poll(enabled).toBe("false");
	await click("Back");
	await settings();
	await expect.poll(enabled).toBe("false");
	await click("Load icons of websites");
	await expect.poll(enabled).toBe("true");
	await click("Back");
	await expect.poll(text).toContain("Private bank");
	await helper.evaluate(() =>
		chrome.extension.getViews({ type: "popup" })[0]?.close(),
	);
});

test("a page that goes on to its sign-in without loading is filled from the popup and the inline menu", async () => {
	const goOn = async () => {
		await page.goto(`${website.url}login?from=start`);
		await page.evaluate(() => history.pushState(null, "", "/login"));
	};
	await goOn();
	await open();
	await selectRow("Private bank");
	await click("Fill in");
	await expect(page.locator("[name=password]")).toHaveValue("never-shown");
	await goOn();
	await page.locator("[name=user]").click();
	await expect.poll(cardText).toContain("frieda");
});
test("the keyboard shortcut fills a Login absent from the previous page and the recent rows", async () => {
	const { port } = new URL(website.url);
	await page.goto(`http://older.localhost:${port}/login`);
	await shortcut();
	await expect(page.locator("[name=password]")).toHaveValue("old-choice");
});
test("cards and identities fill their own fields after selection", async () => {
	await page.goto(`${website.url}checkout`);
	await open();
	await selectRow("Holiday card");
	expect(await text()).not.toContain("4111111111111111");
	await click("Fill in");
	await expect(page.locator("[name=number]")).toHaveValue("4111111111111111");
	await expect(page.locator("[name=street]")).toHaveValue("");
	await open();
	await selectRow("Shipping address");
	await click("Fill in");
	await expect(page.locator("[name=street]")).toHaveValue("Uferweg 3");
});

test("the inline menu offers the matching Login without revealing its contents to the page", async () => {
	await page.goto(`${website.url}login`);
	await page.locator("[name=user]").click();
	await expect.poll(cardText).toContain("frieda");
	expect(await page.content()).not.toContain("never-shown");
	const option = card()?.getByRole("menuitem").first();
	if (!option) throw new Error("Missing inline option");
	await option.hover();
	await page.waitForTimeout(700);
	await option.click();
	await expect(page.locator("[name=password]")).toHaveValue("never-shown");
});
test("the inline menu covers the page to its edge and stays above a late hint", async () => {
	await page.goto(`${website.url}login`);
	const field = page.locator("[name=user]");
	await field.click();
	await expect.poll(cardText).toContain("frieda");
	const list = card();
	if (!list) throw new Error("Missing inline menu");
	// On a system with classic scrollbars a stable gutter leaves a strip of the page visible.
	await expect(list.locator("html")).toHaveCSS("scrollbar-gutter", "auto");
	const option = list.getByRole("menuitem").first();
	const box = await option.boundingBox();
	if (!box) throw new Error("Missing inline option");
	await page.evaluate(({ x, y, width, height }) => {
		const hint = document.createElement("div");
		hint.popover = "manual";
		hint.textContent = "Use your email address";
		hint.style.cssText = `margin:0;inset:auto;left:${x}px;top:${y}px;width:${width}px;height:${height}px;`;
		document.body.append(hint);
		hint.showPopover();
	}, box);
	await option.hover();
	await expect(field).toBeFocused();
	await expect(page.locator(":popover-open")).toBeVisible();
	await page.waitForTimeout(700);
	await option.click();
	await expect(page.locator("[name=password]")).toHaveValue("never-shown");
});
test("a hint elsewhere does not interrupt a keyboard choice in the inline menu", async () => {
	await page.goto(`${website.url}login`);
	const field = page.locator("[name=user]");
	await field.click();
	await expect.poll(cardText).toContain("frieda");
	const list = card();
	if (!list) throw new Error("Missing inline menu");
	const option = list.getByRole("menuitem").first();
	const other = list.getByRole("button", { name: "Another login" });
	await field.press("ArrowDown");
	await expect(option).toBeFocused();
	await page.keyboard.press("ArrowDown");
	await expect(other).toBeFocused();
	await page.evaluate(() => {
		const hint = document.createElement("div");
		hint.popover = "manual";
		hint.textContent = "Saved";
		hint.style.cssText = "margin:0;inset:auto 0 0 auto";
		document.body.append(hint);
		const shown = new Promise<void>((resolve) =>
			hint.addEventListener("toggle", () => resolve(), { once: true }),
		);
		hint.showPopover();
		return shown;
	});
	await expect(other).toBeFocused();
	await page.keyboard.press("ArrowUp");
	await expect(option).toBeFocused();
	// After the backdrop changes, the menu must be visible again for half a second.
	await page.waitForTimeout(700);
	await page.keyboard.press("Enter");
	await expect(page.locator("[name=password]")).toHaveValue("never-shown");
});
test("the popup editor creates, fills and edits a Login through Desktop", async () => {
	const { port } = new URL(website.url);
	await page.goto(`http://workshop.localhost:${port}/login`);
	await open();
	await click("Create login");
	await typeIn("Workshop", "#title");
	await typeIn("lin", "#username");
	await typeIn("first-one", "#password");
	await click("Save and fill in");
	await expect(page.locator("[name=password]")).toHaveValue("first-one");
	await open();
	await expect.poll(text).toContain("Workshop");
	await click("More actions");
	await click("Edit");
	await typeIn("second-one", "#password");
	await click("Save");
	await click("Fill in");
	await expect(page.locator("[name=password]")).toHaveValue("second-one");
	await ask("read");
	expect(app.said.join(" ")).toContain("Workshop");
});
test("HTTP sign-in remembers a correction and keeps the original sign-in separate on redirect", async () => {
	const { port } = new URL(website.url);
	const site = (host: string) => `http://${host}.localhost:${port}`;
	const create = async (host: string, password: string) => {
		await page.goto(`${site(host)}/login`);
		await open();
		await click("Create login");
		await typeIn(host, "#title");
		await typeIn("agency", "#username");
		await typeIn(password, "#password");
		await click("Save and fill in");
		await expect(page.locator("[name=password]")).toHaveValue(password);
		await expect.poll(text).toBe("");
	};
	const accepted = page.getByRole("heading", { name: "Only for staff" });
	await create("stage", "obsolete");
	const first = page.goto(`${site("stage")}/staff`).catch(() => null);
	await expect.poll(text).toContain("before it shows the page");
	expect(await text()).toContain("agency");
	expect(await text()).not.toContain("obsolete");
	await click("Sign in");
	await expect.poll(text).toContain("This login no longer works");
	await typeIn("right", "[name=password]");
	await click("Change and sign in");
	await first;
	await expect(accepted).toBeVisible();
	await expect.poll(cardText).toContain("Saved in Personal");
	await page.goto(`${site("stage")}/login`);
	await shortcut();
	await expect(page.locator("[name=password]")).toHaveValue("right");

	await create("next", "right");
	await create("own", "right");
	const signIn = page
		.goto(`${site("own")}/staff/moved?to=next`)
		.catch(() => null);
	await expect.poll(text).toContain("Sign in automatically");
	await helper.evaluate(() =>
		chrome.extension
			.getViews({ type: "popup" })[0]
			?.document.querySelector<HTMLElement>("[role=switch]")
			?.click(),
	);
	await click("Sign in");
	await expect.poll(text).toContain("next.localhost");
	await click("Sign in");
	await signIn;
	await expect(accepted).toBeVisible();
	expect(page.url()).toBe(`${site("next")}/staff`);
	await page.goto(`${site("own")}/staff/again`, { timeout: 15000 });
	await expect(accepted).toBeVisible();
	await expect.poll(text).toBe("");
});
test("Never for this page suppresses later offers on that site", async () => {
	const { port } = new URL(website.url);
	const submit = async () => {
		await page.goto(`http://quiet.localhost:${port}/login`);
		await page.fill("[name=user]", "quiet");
		await page.locator("[name=password]").pressSequentially("do-not-save");
		await page.keyboard.press("Escape");
		await page.click("button");
		await page.waitForURL("**/session*");
	};
	await submit();
	await expect.poll(cardText).toContain("Save login?");
	await answerCard("Never for this page");
	await expect.poll(cardText).toBe("");
	await submit();
	await page.waitForTimeout(2400);
	expect(await cardText()).toBe("");
});
test("another origin in the same tab cannot receive a matching fill", async () => {
	const other = await openWebsite();
	try {
		await page.goto(`${other.url}login`);
		await open();
		await expect
			.poll(text)
			.toMatch(/another service on this device|Nothing for this page/);
		expect(await text()).not.toContain("Fill in");
		expect(await text()).not.toContain("never-shown");
		await expect(page.locator("[name=password]")).toHaveValue("");
		await close();
	} finally {
		other.close();
	}
});

test("the selected login supplies only the current code on a code page", async () => {
	await page.goto(`${website.url}steps/code`);
	await open();
	await click("Fill in");
	await expect(page.locator("[name=code]")).toHaveValue(/^\d{6}$/);
});

test("an offline save and password change are immediately visible in Desktop and in the next fill", async () => {
	for (const password of ["first-site-password", "second-site-password"]) {
		await page.goto(`${website.url}login`);
		await page.locator("[name=user]").fill("other");
		await page.locator("[name=password]").pressSequentially(password);
		await page.getByText("Sign in").last().click();
		await expect
			.poll(cardText)
			.toContain(
				password.startsWith("first") ? "Save login?" : "Change password?",
			);
		expect(await cardText()).not.toContain(password);
		await answerCard(password.startsWith("first") ? "Save" : "Change");
		await expect.poll(cardText).toContain("Saved in");
		await ask("read");
		expect(app.said.join(" ")).toContain("localhost");
		await page.goto(`${website.url}login`);
		await open();
		await expect.poll(text).toContain("other");
		await selectRow("other");
		await click("Fill in");
		await expect(page.locator("[name=password]")).toHaveValue(password);
	}
});

test("a slow sign-in can finish before the Extension offers to save", async () => {
	await page.goto(`${website.url}login`);
	await page.evaluate(() =>
		document.querySelector("form")?.addEventListener("submit", (event) => {
			event.preventDefault();
			setTimeout(() => location.assign("/session"), 1400);
		}),
	);
	await page.fill("[name=user]", "slower");
	await page.locator("[name=password]").pressSequentially("temporary");
	await page.keyboard.press("Escape");
	await page.click("button");
	await page.waitForTimeout(900);
	expect(await cardText()).not.toContain("Save login?");
	await page.waitForURL("**/session");
	await expect.poll(cardText).toContain("Save login?");
	await answerCard("Not now");
});
test("a rejected login does not ask to save and a two-page change keeps the username", async () => {
	await page.goto(`${website.url}login`);
	await page.evaluate(() =>
		document
			.querySelector("form")
			?.addEventListener("submit", (event) => event.preventDefault()),
	);
	await page.fill("[name=user]", "other");
	await page.locator("[name=password]").pressSequentially("rejected");
	await page.keyboard.press("Escape");
	await page.click("button");
	await page.waitForTimeout(1700);
	expect(await cardText()).not.toMatch(/Change password|Save login/);
	await page.goto(`${website.url}steps/name`);
	await page.locator("[name=user]").pressSequentially("other");
	await page.keyboard.press("Escape");
	await page.click("button");
	await page.waitForURL("**/steps/password*");
	await page.locator("[name=password]").pressSequentially("changed-again");
	await page.keyboard.press("Escape");
	await page.click("button");
	await expect.poll(cardText).toContain("Change password?");
	expect(await cardText()).toContain("other");
	expect(await cardText()).not.toContain("frieda");
	await answerCard("Not now");
});
test("the website verifies the passkey created and used through Desktop", async () => {
	await page.goto(website.url);
	await page.locator("#create").click();
	await expect.poll(text).toContain("Create a passkey?");
	await click("Create");
	await expect(page.locator("output")).toContainText('"isPresent":true');
	await page.goto(`${website.url}?verify=required`);
	await page.locator("#use").click();
	await expect.poll(text).toContain("Sign in with a passkey?");
	await expect.poll(text).toContain("mira");
	await click("Sign in");
	await ask("yes");
	await expect(page.locator("output")).toContainText('"signedIn":"user-7"');
	await expect(page.locator("output")).toContainText('"isVerified":true');
});

test("cancelling the website prompt gives it no assertion", async () => {
	await page.goto(website.url);
	await page.locator("#use").click();
	await expect.poll(text).toContain("Sign in with a passkey?");
	await click("Cancel");
	await expect(page.locator("output")).toContainText("NotAllowedError");
	await expect(page.locator("output")).not.toContainText("signedIn");
});

test("a history change invalidates a choice even when the origin and document stay the same", async () => {
	await page.goto(`${website.url}login`);
	await open();
	await expect.poll(text).toContain("Private bank");
	await page.evaluate(() => history.replaceState(null, "", "/another-page"));
	await expect.poll(text).not.toContain("Private bank");
	await expect(page.locator("[name=password]")).toHaveValue("");
	await helper.evaluate(() =>
		chrome.extension.getViews({ type: "popup" })[0]?.close(),
	);
});

test("aborting the site's request dismisses a verification already waiting in Desktop", async () => {
	await page.goto(`${website.url}?verify=required`);
	await page.locator("#use").click();
	await expect.poll(text).toContain("Sign in with a passkey?");
	await expect.poll(text).toContain("mira");
	await click("Sign in");
	await ask("waiting");
	await page.evaluate("controller.abort()");
	await ask("dismissed");
	await expect(page.locator("output")).toContainText("AbortError");
	await expect.poll(text).toBe("");
});

test("Desktop syncs the offline operations when the same private Server returns", async () => {
	await page.goto(`${website.url}login`);
	await open();
	await expect.poll(text).toContain("Offline.");
	await typeIn("Library");
	await expect.poll(text).toContain("Library");
	await ask("pending");
	expect(app.said.join(" ")).toMatch(/unsent: [1-9]/);
	stop = await startServer(server, home, false);
	await ask("sync");
	await expect
		.poll(
			async () => {
				await ask("pending");
				return app.said;
			},
			{ timeout: 40_000 },
		)
		.toContain("unsent: 0");
	await expect.poll(text).not.toContain("Offline.");
	expect(await text()).toContain("Library");
	await helper.evaluate(() =>
		chrome.extension.getViews({ type: "popup" })[0]?.close(),
	);
	await ask("read");
	expect(app.said.join(" ")).toContain("Private bank");
});

test("losing Desktop during verification ends the request even after reconnection", async () => {
	await page.goto(`${website.url}?verify=required`);
	await page.locator("#use").click();
	await expect.poll(text).toContain("Sign in with a passkey?");
	await expect.poll(text).toContain("mira");
	await click("Sign in");
	await ask("waiting");
	await app.kill();
	await expect(page.locator("output")).toContainText("NotAllowedError");
	await expect.poll(text).toBe("");
	app = start();
	await expectApp("ready");
	await ask("dismissed");
	// Desktop can be ready before the native host has reconnected.
	await open();
	await expect.poll(text).toContain("Private bank");
	await expect(page.locator("output")).not.toContainText("signedIn");
	await helper.evaluate(() =>
		chrome.extension.getViews({ type: "popup" })[0]?.close(),
	);
});

test("a website cannot unlock Desktop or leave a pending save for the next unlock", async () => {
	await ask("lock", "locked");
	await page.goto(`${website.url}login`);
	await page.locator("[name=user]").focus();
	await shortcut();
	await expect.poll(cardText).toContain("Bittery is locked");
	await answerCard("Unlock");
	await expect.poll(text).toContain("Unlock in the desktop app");
	await ask("look", "locked");
	await helper.evaluate(() =>
		chrome.extension.getViews({ type: "popup" })[0]?.close(),
	);
	await page.locator("[name=user]").fill("locked-user");
	await page.locator("[name=password]").pressSequentially("do-not-save");
	await page.getByText("Sign in").last().click();
	await page.waitForURL("**/session*");
	await ask("look", "locked");
	await ask("unlock");
	await page.goto(`${website.url}login`);
	await open();
	await expect.poll(text).toContain("Private bank");
	expect(await text()).not.toContain("locked-user");
	await helper.evaluate(() =>
		chrome.extension.getViews({ type: "popup" })[0]?.close(),
	);
});

test("locks apply both ways and quitting Desktop clears the popup", async () => {
	await page.goto(`${website.url}login`);
	await open();
	await expect.poll(text).toContain("Private bank");
	await click("Lock");
	await expect.poll(text).toContain("Bittery is locked");
	await ask("look", "locked");
	await click("Unlock in the desktop app");
	await expect.poll(text).toContain("Private bank");
	await ask("lock", "locked");
	await expect.poll(text).toContain("Bittery is locked");
	await ask("unlock");
	await expect.poll(text).toContain("Private bank");
	await app.kill();
	await expect.poll(text).toContain("Open the desktop app");
	expect(await text()).toContain("Get the desktop app");
	expect(await text()).toContain("HTTPS without a certificate warning");
	expect(await text()).not.toContain("Private bank");
	await close();
	// A disconnected shortcut can show how to connect, never queue a fill.
	await shortcut();
	await expect.poll(text).toContain("Open the desktop app");
	app = start();
	await expectApp("ready");
	await expect.poll(text).toContain("Private bank");
	await expect(page.locator("[name=password]")).toHaveValue("");
	await ask("off");
	await expect.poll(text).toContain("Open the desktop app");
	await ask("on");
	await click("Try again");
	await expect.poll(text).toContain("Connect to the desktop app");
	expect(await text()).not.toContain("Private bank");
});

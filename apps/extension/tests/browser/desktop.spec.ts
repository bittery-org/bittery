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
const open = () => helper.evaluate(() => chrome.action.openPopup());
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
						...(view?.document.querySelectorAll("button:enabled") ?? []),
					];
					const button = buttons.find((it) => it.textContent?.includes(name)) as
						| HTMLButtonElement
						| undefined;
					button?.click();
					return button ? "clicked" : buttons.map((it) => it.textContent);
				}, name),
			{ message: `Click ${name}` },
		)
		.toBe("clicked");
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
	expect(await text()).not.toContain("never-shown");
	await click("Private bank");
	await expect(page.locator("[name=user]")).toHaveValue("frieda");
	await expect(page.locator("[name=password]")).toHaveValue("never-shown");
});

test("another origin in the same tab cannot see the Login", async () => {
	const other = await openWebsite();
	try {
		await page.goto(`${other.url}login`);
		await open();
		await expect.poll(text).toContain("No matching logins");
		expect(await text()).not.toContain("Private bank");
		await expect(page.locator("[name=password]")).toHaveValue("");
		await helper.evaluate(() =>
			chrome.extension.getViews({ type: "popup" })[0]?.close(),
		);
	} finally {
		other.close();
	}
});

test("the selected login supplies only the current code on a code page", async () => {
	await page.goto(`${website.url}steps/code`);
	await open();
	await click("Private bank");
	await expect(page.locator("[name=code]")).toHaveValue(/^\d{6}$/);
});

test("an offline save and password change are immediately visible in Desktop and in the next fill", async () => {
	for (const password of ["first-site-password", "second-site-password"]) {
		await page.goto(`${website.url}login`);
		await page.locator("[name=user]").fill("other");
		await page.locator("[name=password]").pressSequentially(password);
		await page.getByText("Sign in").last().click();
		await expect
			.poll(text)
			.toContain(
				password.startsWith("first") ? "Save login?" : "Change password?",
			);
		expect(await text()).not.toContain(password);
		await click(password.startsWith("first") ? "New login" : "Change");
		await expect.poll(text).toBe("");
		await ask("read");
		expect(app.said.join(" ")).toContain("localhost");
		await page.goto(`${website.url}login`);
		await open();
		await click("other");
		await expect(page.locator("[name=password]")).toHaveValue(password);
	}
});

test("the website verifies the passkey created and used through Desktop", async () => {
	await page.goto(website.url);
	await page.locator("#create").click();
	await expect.poll(text).toContain("Create a passkey?");
	await click("New login");
	await expect(page.locator("output")).toContainText('"isPresent":true');
	await page.goto(`${website.url}?verify=required`);
	await page.locator("#use").click();
	await expect.poll(text).toContain("Sign in with a passkey?");
	await click("mira");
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
	await click("mira");
	await ask("waiting");
	await page.evaluate("controller.abort()");
	await ask("dismissed");
	await expect(page.locator("output")).toContainText("AbortError");
	await expect.poll(text).toBe("");
});

test("Desktop syncs the offline operations when the same private Server returns", async () => {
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
	await ask("read");
	expect(app.said.join(" ")).toContain("Private bank");
});

test("losing Desktop during verification ends the request even after reconnection", async () => {
	await page.goto(`${website.url}?verify=required`);
	await page.locator("#use").click();
	await expect.poll(text).toContain("Sign in with a passkey?");
	await click("mira");
	await ask("waiting");
	await app.kill();
	await expect(page.locator("output")).toContainText("NotAllowedError");
	await expect.poll(text).toBe("");
	app = start();
	await expectApp("ready");
	await ask("dismissed");
	await expect(page.locator("output")).not.toContainText("signedIn");
});

test("a website cannot unlock Desktop or leave a pending save for the next unlock", async () => {
	await ask("lock", "locked");
	await page.goto(`${website.url}login`);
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
	expect(await text()).not.toContain("Private bank");
	app = start();
	await expectApp("ready");
	await expect.poll(text).toContain("Private bank");
	await ask("off");
	await expect.poll(text).toContain("Open the desktop app");
	await ask("on");
	await click("Try again");
	await expect.poll(text).toContain("Connect to the desktop app");
	expect(await text()).not.toContain("Private bank");
});

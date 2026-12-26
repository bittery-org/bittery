/**
 * The Extension and the desktop app: a real browser, the real native host and the real Core on both
 * sides. `pnpm --filter extension test:e2e:desktop` builds the app for it.
 */

import { existsSync, mkdirSync, mkdtempSync, rmSync } from "node:fs";
import path from "node:path";
import { wholeAddress } from "@bittery/shared/server-address";
import {
	type BrowserContext,
	chromium,
	expect,
	type Page,
	test,
} from "@playwright/test";
import { build } from "vite";
import { E2E_DOOR_KEY } from "../../../web/tests/fixtures/door";
import { browserData, buildDesktopApp, DesktopApp } from "./desktop-app";
import { addLogin, startServer } from "./extension";
import config, { BUILT_EXTENSION } from "./vite.config";
import { openWebsite, type Website } from "./website";

const PERSON = {
	serverUrl: wholeAddress("http://localhost:3020", E2E_DOOR_KEY),
	email: "frieda@example.com",
	masterPassword: "correct horse battery staple",
};

test.describe.configure({ mode: "serial" });

let home: string;
let program: string;
let browser: BrowserContext;
let website: Website;
let windowUrl: string;
let app: DesktopApp;
let start: () => DesktopApp;
let stopServer: (() => Promise<void>) | undefined;

test.beforeAll(async () => {
	test.setTimeout(900_000);
	stopServer = await startServer();
	// The app takes only a place where nobody else can write, and that is no folder for temporary files.
	const cache = path.dirname(BUILT_EXTENSION);
	mkdirSync(cache, { recursive: true });
	home = mkdtempSync(path.join(cache, "desktop-"));
	program = buildDesktopApp(home);
	await build({ ...config, configFile: false, logLevel: "warn" });
	website = await openWebsite();
	const profile = browserData(home);
	mkdirSync(profile, { recursive: true });
	browser = await chromium.launchPersistentContext(profile, {
		channel: "chromium",
		args: [
			`--disable-extensions-except=${BUILT_EXTENSION}`,
			`--load-extension=${BUILT_EXTENSION}`,
		],
	});
	const [worker = await browser.waitForEvent("serviceworker")] =
		browser.serviceWorkers();
	windowUrl = new URL("/popup.html", worker.url()).href;

	const page = await openWindow();
	const { secretKey } = await page.evaluate(async (person) => {
		const kit = await window.client.prepareSignup();
		await window.client.completeSignup({
			...person,
			name: "Frieda Holm",
			vaultName: "Personal",
			invitationToken: null,
			insecureTransportConfirmed: true,
		});
		return kit;
	}, PERSON);
	await page.close();
	start = () => new DesktopApp(program, home, { ...PERSON, secretKey });
});

test.afterAll(async () => {
	await app?.kill();
	await browser?.close();
	website?.close();
	await stopServer?.();
	if (home) rmSync(home, { recursive: true, force: true });
});

async function openWindow(): Promise<Page> {
	const page = await browser.newPage();
	await page.goto(windowUrl);
	return page;
}

const session = (page: Page) =>
	page.evaluate(() => window.client.session().getSnapshot().state);
const inApp = (page: Page) =>
	page.evaluate(
		() =>
			window.client.session().getSnapshot().accounts[0]?.inDesktopApp ?? null,
	);
const expectSession = (page: Page, state: string) =>
	expect.poll(() => session(page), { timeout: 20_000 }).toBe(state);
const expectApp = (said: string) =>
	expect.poll(() => app.said, { timeout: 20_000 }).toContain(said);
/** The window waits a moment, because a website can choose when it opens. */
const clickCalmly = async (page: Page, name: string) => {
	await expect(page.getByRole("button", { name })).toBeVisible();
	await page.waitForTimeout(700);
	await page.getByRole("button", { name }).click();
};
const ask = async (order: string, said: string) => {
	app.said.length = 0;
	app.tell(order);
	await expectApp(`${order}: ${said}`);
};

test("whoever has unlocked the app has unlocked the extension", async () => {
	const page = await openWindow();
	await expectSession(page, "unlocked");
	await page.evaluate(() => {
		const { accountId } = window.client.session().getSnapshot();
		return window.client.lock(accountId ?? "");
	});
	await expectSession(page, "locked");
	await expect(page.getByPlaceholder("Master password")).toBeVisible();

	app = start();
	await expectApp("ready");
	// Somebody has locked the extension by hand, so it waits for a click or for the app to lock.
	await page.reload();
	await expect(page.getByText("opens together with")).toBeVisible();
	await clickCalmly(page, "Unlock");
	await expectSession(page, "unlocked");
	await expect.poll(() => inApp(page)).toBe("unlocked");

	await ask("lock", "locked");
	await expectSession(page, "locked");
	await expect(page.getByPlaceholder("Master password")).toHaveCount(0);
	await expect(page.locator("html")).toHaveClass(/dark/);
	await ask("unlock", "open");
	await expectSession(page, "unlocked");
	await page.close();
});

test("a finger opens both, and the lock closes both", async () => {
	const page = await openWindow();
	await page.getByRole("button", { name: "Lock", exact: true }).click();
	await expectSession(page, "locked");
	await ask("look", "locked");

	// What comes too early was meant for something else.
	await page.reload();
	await page.getByRole("button", { name: "Touch ID" }).click();
	await page.keyboard.press("Enter");
	await ask("look", "locked");
	expect(app.said).not.toContain("finger");
	await clickCalmly(page, "Touch ID");
	await expectApp("finger");
	await expectSession(page, "unlocked");
	await ask("look", "open");
	await page.close();
});

test("a passkey also asks for the app while that has locked, and not for a password", async () => {
	await ask("lock", "locked");
	// The real window closes as soon as another tab opens, so another page looks into it.
	const helper = await openWindow();
	const page = await browser.newPage();
	await page.goto(website.url);
	const look = () =>
		helper.evaluate(() => {
			const [view] = chrome.extension.getViews({ type: "popup" });
			return {
				text: view?.document.body.textContent ?? "",
				passwords:
					view?.document.querySelectorAll("[type=password]").length ?? 0,
			};
		});
	const press = (name: string) =>
		helper.evaluate((name) => {
			const [view] = chrome.extension.getViews({ type: "popup" });
			const buttons = [...(view?.document.querySelectorAll("button") ?? [])];
			const button = buttons.find((it) => it.textContent === name);
			button?.click();
			return button !== undefined && !button.disabled;
		}, name);
	await page.click("#create");
	await expect.poll(async () => (await look()).text).toContain("Touch ID");
	expect((await look()).text).toContain("Create a passkey?");
	expect((await look()).passwords).toBe(0);
	await page.waitForTimeout(700);
	expect(await press("Touch ID")).toBe(true);
	await expectApp("finger");
	await expect.poll(() => press("Create")).toBe(true);
	await expect(page.locator("output")).toContainText("made");
	await page.close();
	await helper.close();
});

test("the list at a field opens with a finger, and a website cannot do that", async () => {
	await ask("lock", "locked");
	const page = await browser.newPage();
	await page.goto(`http://localhost:${new URL(website.url).port}/login`);
	await page.click("[name=user]");
	// The website cannot reach into it, and so neither can a selector.
	const listOf = () =>
		page.frames().find((it) => it.url().endsWith("/list.html"));
	await expect.poll(() => listOf() !== undefined).toBe(true);
	const list = listOf();
	if (!list) throw new Error("no list");
	const button = list.getByRole("button", { name: "Touch ID" });
	await expect(button).toBeVisible();
	// What a script does is no click.
	await page.evaluate(() => {
		for (const host of document.querySelectorAll("html > div"))
			host.dispatchEvent(new MouseEvent("click", { bubbles: true }));
	});
	await ask("look", "locked");
	// Nobody clicks what has just come under the pointer.
	await button.hover();
	await page.waitForTimeout(800);
	await button.click();
	await expectApp("finger");
	const window = await openWindow();
	await expectSession(window, "unlocked");
	await window.close();
	await page.close();
});

test("the extension closes with the app, and opens with the next one", async () => {
	const page = await openWindow();
	await expectSession(page, "unlocked");
	await addLogin(page, {
		title: "Bakery",
		url: "https://bakery.example",
		username: "frieda",
	});
	// The app hears of it from the Server and keeps it in its files.
	await expect
		.poll(() => {
			app.tell("read");
			return app.said;
		})
		.toContain("read: Bakery");
	await app.kill();
	await expectSession(page, "locked");
	await expect(page.getByPlaceholder("Master password")).toBeVisible();

	app = start();
	await expectApp("ready");
	expect(app.said).toContain("stored: Bakery");
	await expectSession(page, "unlocked");

	// Chrome ends the service worker, and with it the connection. It is back so soon that asking now and then
	// could miss that the extension was locked.
	const states = await page.evaluateHandle(() => {
		const session = window.client.session();
		const all: string[] = [];
		session.subscribe(() => all.push(session.getSnapshot().state));
		return all;
	});
	const devtools = await browser.newCDPSession(page);
	await devtools.send("ServiceWorker.enable");
	await devtools.send("ServiceWorker.stopAllWorkers");
	await expect
		.poll(() =>
			states.evaluate(
				(all) => all.includes("locked") && all.at(-1) === "unlocked",
			),
		)
		.toBe(true);
	await page.close();
});

/** The document that runs the Runtime. Each one that is opened has another id. */
const runtimeDocument = (page: Page) =>
	page.evaluate(async () => {
		const [document] = await chrome.runtime.getContexts({
			contextTypes: [chrome.runtime.ContextType.OFFSCREEN_DOCUMENT],
		});
		return document?.contextId;
	});

test("a Runtime that has just started follows the app by itself", async () => {
	const page = await openWindow();
	await expectSession(page, "unlocked");
	const before = await runtimeDocument(page);
	expect(before).toBeDefined();
	// The window goes with it, so nobody may be left to say that it is closed.
	await page.evaluate(() => chrome.offscreen.closeDocument()).catch(() => {});
	await page.close().catch(() => {});
	const next = await openWindow();
	await expectSession(next, "unlocked");
	expect(await runtimeDocument(next)).not.toBe(before);
	await expect(next.getByPlaceholder("Master password")).toHaveCount(0);
	await next.close();
});

test("at the first start one click brings the Account from the app", async () => {
	const page = await openWindow();
	await expectSession(page, "unlocked");
	await page.evaluate(() => {
		const { accountId } = window.client.session().getSnapshot();
		return window.client.signOut(accountId ?? "");
	});
	await expect(page.getByText("Welcome to Bittery")).toBeVisible();

	const connect = page.getByRole("button", {
		name: "Connect to the desktop app",
	});
	// Nobody types anything, but the app asks. Whoever says no is not asked again.
	await connect.click();
	await expect(page.getByText("Answer in the desktop app")).toBeVisible();
	await ask("no", "open");
	await expect(page.getByText("has not shared anything")).toBeVisible();
	await connect.click();
	await expect(page.getByText("has not shared anything")).toBeVisible();
	// The app answers this one by itself. The words from before are gone as long as it takes.
	await page.waitForTimeout(1_000);
	await expect(page.getByText("has not shared anything")).toBeVisible();
	await expect(connect).toBeEnabled();
	expect(await session(page)).toBe("signedOut");

	await ask("settings", "open");
	await connect.click();
	await ask("yes", "open");
	// The app opens it like every other Account that both have.
	await expectSession(page, "unlocked");
	await expect.poll(() => inApp(page)).toBe("unlocked");
	const devices = await page.evaluate(async () => {
		const { accountId } = window.client.session().getSnapshot();
		const sessions = await window.client.readDeviceSessions({
			accountId: accountId ?? "",
		});
		return sessions.map((it) => [it.platform, it.isCurrentSession]);
	});
	expect(devices.sort()).toEqual([
		["desktop", false],
		["extension", true],
	]);
	await page.close();
});

test("switched off, the browser has no way to the app any more", async () => {
	const entry = path.join(
		browserData(home),
		"NativeMessagingHosts/com.bittery.desktop.json",
	);
	expect(existsSync(entry)).toBe(true);
	const page = await openWindow();
	await expectSession(page, "unlocked");
	const hasKeptSession = () =>
		page.evaluate(() =>
			Object.keys(localStorage).some((key) => key.endsWith(":kept-session")),
		);
	expect(await hasKeptSession()).toBe(true);
	await ask("off", "open");
	await expectSession(page, "locked");
	await expect.poll(hasKeptSession).toBe(false);
	expect(existsSync(entry)).toBe(false);
	await page.reload();
	await page.getByPlaceholder("Master password").fill(PERSON.masterPassword);
	await page.keyboard.press("Enter");
	await expectSession(page, "unlocked");
	expect(await inApp(page)).toBeNull();
	await page.close();
});

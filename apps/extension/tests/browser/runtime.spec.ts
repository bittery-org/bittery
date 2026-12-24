import { mkdtempSync, rmSync } from "node:fs";
import { createServer, type Server } from "node:http";
import type { AddressInfo } from "node:net";
import { tmpdir } from "node:os";
import path from "node:path";
import {
	type BrowserContext,
	chromium,
	expect,
	type Page,
	test,
} from "@playwright/test";
import { build } from "vite";
import config, { BUILT_EXTENSION } from "./vite.config";

const SERVER_URL = "http://localhost:3020";
const PASSWORD = "correct horse battery staple";

let profile: string;
let browser: BrowserContext;
let website: Server;
let websiteUrl: string;
let windowUrl: string;

test.describe.configure({ mode: "serial" });

test.beforeAll(async () => {
	test.setTimeout(300_000);
	await build({ ...config, configFile: false, logLevel: "warn" });
	website = createServer((_, response) => {
		response.setHeader("content-type", "text/html");
		response.end("<!doctype html><title>A website</title>");
	}).listen(0, "localhost");
	await new Promise((resolve) => website.once("listening", resolve));
	websiteUrl = `http://localhost:${(website.address() as AddressInfo).port}/`;
	profile = mkdtempSync(path.join(tmpdir(), "bittery-extension-"));
	browser = await chromium.launchPersistentContext(profile, {
		channel: "chromium",
		// For the oldest version that Bittery supports.
		executablePath: process.env.BITTERY_CHROME,
		args: [
			`--disable-extensions-except=${BUILT_EXTENSION}`,
			`--load-extension=${BUILT_EXTENSION}`,
		],
	});
	const [worker = await browser.waitForEvent("serviceworker")] =
		browser.serviceWorkers();
	windowUrl = new URL("/popup.html", worker.url()).href;
});

test.afterAll(async () => {
	await browser?.close();
	website?.close();
	if (profile) rmSync(profile, { recursive: true, force: true });
});

async function openWindow(): Promise<Page> {
	const page = await browser.newPage();
	await page.goto(windowUrl);
	return page;
}

const session = (page: Page) =>
	page.evaluate(() => window.client.session().getSnapshot().state);

const accountId = (page: Page) =>
	page.evaluate(() => window.client.session().getSnapshot().accountId ?? "");

const unlock = async (page: Page) =>
	page.evaluate(
		([accountId = "", masterPassword = ""]) =>
			window.client.quickUnlock({ accountId, masterPassword }),
		[await accountId(page), PASSWORD],
	);

test("somebody signs in, locks and unlocks", async () => {
	const page = await openWindow();
	const account = { serverUrl: SERVER_URL, email: "mira@example.com" };
	const { secretKey } = await page.evaluate(
		async (input) => {
			const kit = await window.client.prepareSignup();
			await window.client.completeSignup({
				...input,
				name: "Mira Sommer",
				invitationToken: null,
				insecureTransportConfirmed: true,
			});
			return kit;
		},
		{ ...account, masterPassword: PASSWORD },
	);
	await expect.poll(() => session(page)).toBe("unlocked");

	await page.evaluate((id) => window.client.signOut(id), await accountId(page));
	await expect.poll(() => session(page)).toBe("signedOut");
	await page.evaluate((input) => window.client.signIn(input), {
		...account,
		masterPassword: PASSWORD,
		secretKey,
		insecureTransportConfirmed: true,
	});
	await expect.poll(() => session(page)).toBe("unlocked");

	await page.evaluate((id) => window.client.lock(id), await accountId(page));
	await expect.poll(() => session(page)).toBe("locked");
	await unlock(page);
	await expect.poll(() => session(page)).toBe("unlocked");
	await page.close();
});

/** The browser gives every start of the service worker another id. */
const serviceWorkers = (page: Page) =>
	page.evaluate(async () => {
		const { BACKGROUND } = chrome.runtime.ContextType;
		const found = await chrome.runtime.getContexts({
			contextTypes: [BACKGROUND],
		});
		return found.map(({ contextId }) => contextId);
	});

test("it stays unlocked while the window is closed and the service worker restarts", async () => {
	const before = await openWindow();
	await expect.poll(() => session(before)).toBe("unlocked");
	const [first] = await serviceWorkers(before);
	expect(first).toBeDefined();
	const devtools = await browser.newCDPSession(before);
	await devtools.send("ServiceWorker.enable");
	await devtools.send("ServiceWorker.stopAllWorkers");
	await expect.poll(() => serviceWorkers(before)).toEqual([]);
	// The open window goes on without the service worker.
	await before.evaluate(() => window.client.recheckDevice());
	expect(await session(before)).toBe("unlocked");
	expect(await serviceWorkers(before)).toEqual([]);
	await before.close();

	const after = await openWindow();
	await expect.poll(() => session(after)).toBe("unlocked");
	const [second] = await serviceWorkers(after);
	expect(second).toBeDefined();
	expect(second).not.toBe(first);
	await after.close();
});

test("a website gets nothing, whatever it calls itself", async () => {
	const page = await browser.newPage();
	await page.goto(`${websiteUrl}attack`);
	const root = page.locator("html[data-result]");
	await expect(root).toBeAttached();
	expect(
		JSON.parse((await root.getAttribute("data-result")) ?? ""),
	).toStrictEqual({
		asWindow: { closed: true, answers: [] },
		asNobody: { closed: false, answers: [] },
		canReadStorage: false,
		databases: 0,
	});
	await page.close();
});

test("without its document everything is locked", async () => {
	const page = await openWindow();
	await expect.poll(() => session(page)).toBe("unlocked");
	const reloaded = page.waitForEvent("load");
	await page
		.evaluate(() => chrome.offscreen.closeDocument())
		.catch(() => undefined);
	await reloaded;
	await expect.poll(() => session(page)).toBe("locked");
	await unlock(page);
	await expect.poll(() => session(page)).toBe("unlocked");
	await page.close();
});

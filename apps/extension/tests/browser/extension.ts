/**
 * What the browser tests of the Extension have in common. Each file has a Server, a browser and an Account
 * of its own, so one that fails takes no other file with it.
 */

import { type ChildProcess, spawn } from "node:child_process";
import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { fileURLToPath } from "node:url";
import { wholeAddress } from "@bittery/shared/server-address";
import {
	type BrowserContext,
	chromium,
	expect,
	type Locator,
	type Page,
	test,
} from "@playwright/test";
import { build } from "vite";
import { E2E_SERVER_RATE_LIMITS } from "../../../web/tests/e2e-server-env";
import { E2E_DOOR_KEY } from "../../../web/tests/fixtures/door";
import {
	E2E_POSTGRES_BASE_URL,
	EMPTY_E2E_DATABASE,
} from "../../../web/tests/fixtures/e2e-database";
import config, { BUILT_EXTENSION } from "./vite.config";
import { openWebsite, type Website } from "./website";

const extension = fileURLToPath(new URL("../..", import.meta.url));
export const SERVER = "http://localhost:3020";
export const SERVER_URL = wholeAddress(SERVER, E2E_DOOR_KEY);
export const PASSWORD = "correct horse battery staple";
/** The first `cargo build` of a computer takes long. */
const SERVER_STARTS_MS = 600_000;

/**
 * A Server without any Account. The port and the database are also used by the tests of apps/web, so only
 * one of the two runs at a time.
 */
export async function startServer(): Promise<() => Promise<void>> {
	const server: ChildProcess = spawn("node", ["../web/tests/e2e-launch.mjs"], {
		cwd: extension,
		stdio: ["ignore", "ignore", "inherit"],
		env: {
			...process.env,
			...E2E_SERVER_RATE_LIMITS,
			HOST: "127.0.0.1",
			PORT: "3020",
			DATABASE_URL: `${E2E_POSTGRES_BASE_URL}/${EMPTY_E2E_DATABASE}`,
			NODE_ENV: "test",
			BITTERY_ENABLE_DEV_AUTH_STUBS: "false",
			BITTERY_DEV_MAIL_OUTBOX: path.join(
				extension,
				"node_modules/.cache/mail-outbox",
			),
			BITTERY_DOOR_KEY: E2E_DOOR_KEY,
			JWT_SECRET: "e2e-jwt-secret-not-used-outside-tests",
			WEB_APP_URL: SERVER,
			TRUST_PROXY_MODE: "none",
		},
	});
	const gone = new Promise<void>((resolve) =>
		server.once("exit", () => resolve()),
	);
	const isUp = () =>
		fetch(`${SERVER}/healthz`).then(
			({ ok }) => ok,
			() => false,
		);
	await expect
		.poll(
			async () => {
				if (server.exitCode !== null) throw new Error("The Server has ended.");
				return isUp();
			},
			{ timeout: SERVER_STARTS_MS },
		)
		.toBe(true);
	return async () => {
		server.kill();
		await gone;
	};
}

export let browser: BrowserContext;
export let website: Website;
export let windowUrl: string;

/** For a whole file. Its tests follow each other in one browser. */
export function useExtension({ isSignedIn }: { isSignedIn: boolean }): void {
	let profile: string;
	let stopServer: (() => Promise<void>) | undefined;
	test.describe.configure({ mode: "serial" });

	test.beforeAll(async () => {
		test.setTimeout(SERVER_STARTS_MS);
		stopServer = await startServer();
		await build({ ...config, configFile: false, logLevel: "warn" });
		website = await openWebsite();
		profile = mkdtempSync(path.join(tmpdir(), "bittery-extension-"));
		browser = await chromium.launchPersistentContext(profile, {
			channel: "chromium",
			args: [
				`--disable-extensions-except=${BUILT_EXTENSION}`,
				`--load-extension=${BUILT_EXTENSION}`,
				"--host-resolver-rules=MAP *.example localhost, MAP *.home localhost",
			],
		});
		const [worker = await browser.waitForEvent("serviceworker")] =
			browser.serviceWorkers();
		windowUrl = new URL("/popup.html", worker.url()).href;
		if (!isSignedIn) return;
		const page = await openWindow();
		await signUp(page);
		await page.close();
	});

	test.afterAll(async () => {
		await browser?.close();
		website?.close();
		await stopServer?.();
		if (profile) rmSync(profile, { recursive: true, force: true });
	});
}

/** The first Account of the Server. Answers its Secret Key. */
export async function signUp(page: Page): Promise<string> {
	const { secretKey } = await page.evaluate(
		async (input) => {
			const kit = await window.client.prepareSignup();
			await window.client.completeSignup({
				...input,
				name: "Mira Sommer",
				vaultName: "Personal",
				invitationToken: null,
				insecureTransportConfirmed: true,
			});
			return kit;
		},
		{
			serverUrl: SERVER_URL,
			email: "mira@example.com",
			masterPassword: PASSWORD,
		},
	);
	await expect.poll(() => session(page)).toBe("unlocked");
	return secretKey;
}

export async function addLogin(
	helper: Page,
	login: { title: string; url: string; username: string },
): Promise<void> {
	await expectItems(helper);
	await helper.evaluate(
		async ({ accountId, login }) => {
			const items = window.client.items(accountId).getSnapshot();
			if (items.state !== "ready") throw new Error("nothing is here");
			await window.client.createItem({
				accountId,
				vaultId: items.value.vaults[0]?.vaultId ?? "",
				draft: {
					category: "login",
					data: {
						...login,
						password: "never-shown",
						customFields: [],
						tags: [],
					},
				},
			});
		},
		{ accountId: await accountId(helper), login },
	);
}

/** The key takes the frame away that it arrives in. Then the browser may never say that it has arrived. */
export async function pressAway(page: Page, key: string): Promise<void> {
	const gone = page.waitForEvent("framedetached", { timeout: 10_000 });
	page.keyboard.press(key).catch(() => {});
	await gone;
}

/** A window that has just opened does not know its Account yet. */
export async function openWindow(): Promise<Page> {
	const page = await browser.newPage();
	await page.goto(windowUrl);
	await expect.poll(() => session(page)).not.toBe("loading");
	return page;
}

export const session = (page: Page) =>
	page.evaluate(() => window.client.session().getSnapshot().state);

export const accountId = (page: Page) =>
	page.evaluate(() => window.client.session().getSnapshot().accountId ?? "");

/** A window that has just opened does not have the entries yet. */
export const expectItems = (page: Page) =>
	expect
		.poll(() =>
			page.evaluate(() => {
				const { accountId } = window.client.session().getSnapshot();
				return window.client.items(accountId ?? "").getSnapshot().state;
			}),
		)
		.toBe("ready");

export const unlock = async (page: Page) =>
	page.evaluate(
		([accountId = "", masterPassword = ""]) =>
			window.client.quickUnlock({ accountId, masterPassword }),
		[await accountId(page), PASSWORD],
	);

export interface Look {
	page: Page;
	helper: Page;
	/** What the window shows, or nothing without one. */
	text(): Promise<string>;
	visit(path?: string): Promise<void>;
	click(name: string, kind?: string): Promise<void>;
	type(value: string, field?: string): Promise<void>;
	/** What the website says in the end. */
	answer(): Promise<unknown>;
}

/**
 * The window at the sign of Bittery. No tool can drive it, but another page of the Extension reaches
 * into it.
 */
export async function withWindow(act: (look: Look) => Promise<void>) {
	const helper = await openWindow();
	const page = await browser.newPage();
	await page.bringToFront();
	const text = () =>
		helper.evaluate(
			() =>
				// It may just begin.
				chrome.extension.getViews({ type: "popup" })[0]?.document.body
					?.textContent ?? "",
		);
	const look: Look = {
		page,
		helper,
		text,
		visit: async (path = "") => {
			await page.goto(`${website.url}${path}`);
		},
		click: async (name, kind = "button") => {
			const click = () =>
				helper.evaluate(
					([name = "", kind = ""]) => {
						const [view] = chrome.extension.getViews({ type: "popup" });
						const buttons = [
							...(view?.document.querySelectorAll<HTMLElement>(kind) ?? []),
						].filter((it) => it.checkVisibility() && !it.matches(":disabled"));
						const nameOf = (it: HTMLElement) => it.ariaLabel ?? it.textContent;
						// A row in a menu says more than the name.
						const button = buttons.find((it) =>
							kind === "button"
								? nameOf(it) === name
								: nameOf(it).includes(name),
						);
						button?.click();
						// Without it the test says what is there instead.
						return button ? "clicked" : buttons.map(nameOf);
					},
					[name, kind],
				);
			await expect.poll(click, { message: `click "${name}"` }).toBe("clicked");
		},
		type: (value, field = "[type=password]") =>
			helper.evaluate(
				([value = "", field = ""]) => {
					const [view] = chrome.extension.getViews({ type: "popup" });
					const input = view?.document.querySelector(field);
					if (!input) throw new Error("nothing to type into");
					// A shown password has several lines, and is another kind of field.
					Object.getOwnPropertyDescriptor(
						Object.getPrototypeOf(input),
						"value",
					)?.set?.call(input, value);
					input.dispatchEvent(new Event("input", { bubbles: true }));
				},
				[value, field],
			),
		answer: async () => {
			const output = page.locator("output");
			await expect(output).not.toBeEmpty();
			return JSON.parse((await output.textContent()) ?? "");
		},
	};
	try {
		await act(look);
		// Nothing stays open.
		await expect.poll(text).toBe("");
	} finally {
		await page.close();
		await helper.close();
	}
}

export const typeInto = (type: Look["type"]) =>
	type(PASSWORD).then(
		() => true,
		() => false,
	);

/** Clicks, and waits until that has come to the target. It may come and still not count for Bittery. */
export async function clickComes(
	target: Locator,
	click: () => Promise<void>,
): Promise<void> {
	const came = target.evaluate(
		(it) =>
			new Promise<void>((resolve) =>
				it.addEventListener("click", () => resolve(), { once: true }),
			),
	);
	// So that the target listens before the click comes.
	await target.evaluate(() => {});
	await click();
	await came;
}

/** Somebody types a login into a website and answers the question about it. */
export function signingIn(page: Page, helper: Page) {
	const { port } = new URL(website.url);
	const card = () =>
		page.frames().find((it) => it.url().endsWith("/list.html"));
	return {
		card,
		words: async () =>
			(await card()
				?.locator("body")
				.innerText()
				.catch(() => "")) ?? "",
		signIn: async (
			password: string,
			host = "kornblume",
			/** What happens after the last letter. */
			before: () => Promise<unknown> = async () => {},
		) => {
			await page.goto(`http://${host}.localhost:${port}/login`);
			await page.fill("[name=user]", "mira@example.com");
			// Only what somebody types leads to a question.
			await page.locator("[name=password]").pressSequentially(password);
			await page.keyboard.press("Escape");
			await before();
			await page.click("button");
			await page.waitForURL("**/session**");
		},
		answer: async (name: string) => {
			await expect.poll(() => card() !== undefined).toBe(true);
			const button = card()?.getByRole("button", { name, exact: true });
			if (!button) throw new Error(`Nothing asks for "${name}".`);
			await button.hover();
			await page.waitForTimeout(800);
			await button.click();
		},
		/** The names and passwords of the logins that are called like this. */
		saved: async (title = "Kornblume") => {
			await expectItems(helper);
			return helper.evaluate(
				({ accountId, title }) => {
					const items = window.client.items(accountId).getSnapshot();
					if (items.state !== "ready") throw new Error("nothing is here");
					return items.value.items.flatMap(({ data, deletedAt }) =>
						data.category === "login" && data.data.title === title && !deletedAt
							? [[data.data.username, data.data.password]]
							: [],
					);
				},
				{ accountId: await accountId(helper), title },
			);
		},
	};
}

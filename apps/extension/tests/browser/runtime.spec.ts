import { mkdtempSync, rmSync } from "node:fs";
import { tmpdir } from "node:os";
import path from "node:path";
import { wholeAddress } from "@bittery/shared/server-address";
import {
	type BrowserContext,
	type CDPSession,
	chromium,
	expect,
	type Page,
	test,
} from "@playwright/test";
import { build } from "vite";
import { E2E_DOOR_KEY } from "../../../web/tests/fixtures/door";
import config, { BUILT_EXTENSION } from "./vite.config";
import { openWebsite, type Website } from "./website";

const SERVER = "http://localhost:3020";
const SERVER_URL = wholeAddress(SERVER, E2E_DOOR_KEY);
const PASSWORD = "correct horse battery staple";
const OTHER_ACCOUNT = {
	serverUrl: SERVER_URL,
	email: "karla@example.com",
	name: "Karla Winter",
	vaultName: "Private",
	masterPassword: "another good password",
	insecureTransportConfirmed: true,
};

let profile: string;
let browser: BrowserContext;
let website: Website;
let windowUrl: string;

test.describe.configure({ mode: "serial" });

test.beforeAll(async () => {
	test.setTimeout(300_000);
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

/** A window that has just opened does not have the entries yet. */
const expectItems = (page: Page) =>
	expect
		.poll(() =>
			page.evaluate(() => {
				const { accountId } = window.client.session().getSnapshot();
				return window.client.items(accountId ?? "").getSnapshot().state;
			}),
		)
		.toBe("ready");

const unlock = async (page: Page) =>
	page.evaluate(
		([accountId = "", masterPassword = ""]) =>
			window.client.quickUnlock({ accountId, masterPassword }),
		[await accountId(page), PASSWORD],
	);

test("only the whole address opens the Server, and its secret part is not kept", async () => {
	const page = await openWindow();
	const address = page.getByLabel("Address", { exact: true });
	const go = async (typed: string) => {
		await address.fill(typed);
		await page.getByRole("button", { name: "Continue" }).click();
	};
	await go(SERVER);
	await expect(page.getByText("The part after the # is missing")).toBeVisible();
	await expect(page.getByText("on your Emergency Kit")).toBeVisible();
	await go(wholeAddress(SERVER, E2E_DOOR_KEY.slice(0, 9)));
	await expect(page.getByText("is not complete")).toBeVisible();
	await go(wholeAddress(SERVER, E2E_DOOR_KEY.replace("e2ee", "e2ef")));
	await expect(page.getByText("does not open the server")).toBeVisible();
	await go(SERVER_URL);
	await expect(page.getByLabel("Email")).toBeVisible();
	await expect(page.locator("main")).toContainText("localhost:3020");
	await expect(page.locator("main")).not.toContainText(E2E_DOOR_KEY);
	const kept = await page.evaluate(() => JSON.stringify({ ...localStorage }));
	expect(kept).toContain(SERVER);
	expect(kept).not.toContain(E2E_DOOR_KEY.slice(0, 9));
	await page.close();
});

test("somebody signs in, locks and unlocks", async () => {
	const page = await openWindow();
	const account = { serverUrl: SERVER_URL, email: "mira@example.com" };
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

test("the window distinguishes an empty Account from a copy that has yet to arrive", async () => {
	const page = await openWindow();
	await expectItems(page);
	const search = page.getByRole("combobox", { name: "What do you need?" });
	const empty = page.getByText("Nothing saved yet");
	await expect(empty).toBeVisible();
	// Only this window is offline. The Server stays available to the rest of the browser.
	const offline = (completeAt: string | null) =>
		page.evaluate((completeAt) => {
			const session = window.client.session();
			const snapshot = { ...session.getSnapshot(), offline: { completeAt } };
			session.getSnapshot = () => snapshot;
		}, completeAt);
	await offline(null);
	await search.fill("Bakery");
	await expect(
		page.getByText("Offline, and nothing is loaded here yet"),
	).toBeVisible();
	await search.clear();
	await expect(empty).toBeHidden();
	await offline(new Date().toISOString());
	await search.fill("Bakery");
	await expect(
		page.getByRole("status").filter({ hasText: "Offline" }),
	).toContainText("What you change is sent later.");
	await search.clear();
	await expect(empty).toBeVisible();
	await page.close();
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
	await page.goto(`${website.url}attack`);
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

/**
 * The window at the sign of Bittery. No tool can drive it, but another page of the Extension reaches
 * into it.
 */
async function withWindow(act: (look: Look) => Promise<void>) {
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

interface Look {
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

/** Stands for the passkeys of the browser itself. It verifies, and Bittery does not without a password. */
async function browserHasPasskeys(page: Page): Promise<CDPSession> {
	const devtools = await browser.newCDPSession(page);
	await devtools.send("WebAuthn.enable");
	await devtools.send("WebAuthn.addVirtualAuthenticator", {
		options: {
			protocol: "ctap2",
			transport: "internal",
			hasResidentKey: true,
			hasUserVerification: true,
			isUserVerified: true,
			automaticPresenceSimulation: true,
		},
	});
	return devtools;
}

const SIGNED_IN = {
	isReal: true,
	signedIn: "user-7",
	isPresent: true,
	isVerified: false,
	counter: 0,
};

test("a website creates a passkey and signs in with it", async () => {
	await withWindow(async ({ page, visit, click, text, answer }) => {
		await visit();
		await page.click("#create");
		await expect.poll(text).toContain("localhost");
		await click("Create");
		expect(await answer()).toEqual({
			isReal: true,
			made: { isPresent: true, isVerified: false, counter: 0 },
		});

		await page.click("#use");
		await expect.poll(text).toContain("mira");
		await click("Sign in");
		expect(await answer()).toEqual(SIGNED_IN);

		// The website knows this passkey, so there is no second one.
		await page.click("#create");
		await click("Create");
		expect(await answer()).toEqual({ error: "InvalidStateError" });
	});
});

test("the person or the website changes its mind", async () => {
	await withWindow(async ({ page, visit, click, text, answer }) => {
		await visit();
		await page.click("#use");
		await click("Cancel");
		expect(await answer()).toEqual({ error: "NotAllowedError" });

		await page.click("#use");
		await expect.poll(text).toContain("mira");
		await page.evaluate("controller.abort()");
		expect(await answer()).toEqual({ error: "AbortError" });
		await expect.poll(text).toBe("");

		await page.click("#use");
		await expect.poll(text).toContain("mira");
		await visit();
		await expect.poll(text).toBe("");

		await browserHasPasskeys(page);
		await page.click("#create");
		await click("Another device");
		expect(await answer()).toMatchObject({ made: { isVerified: true } });
	});
});

test("only a click on the page itself asks", async () => {
	await withWindow(async ({ page, visit, text }) => {
		await visit();
		const devtools = await browserHasPasskeys(page);
		// The website asks by itself while it loads.
		await visit("?now=use");
		// Whatever Playwright does in a page counts as a click there, and this does not.
		const answer = async () => {
			const { result } = await devtools.send("Runtime.evaluate", {
				expression: "document.querySelector('output').textContent",
				userGesture: false,
			});
			return result.value;
		};
		await expect.poll(answer).toBe('{"error":"NotAllowedError"}');
		expect(await text()).toBe("");

		await visit("around");
		const frame = page.frameLocator("iframe");
		await frame.locator("#create").click();
		await expect(frame.locator("output")).toContainText('"isVerified":true');
		expect(await text()).toBe("");
	});
});

test("a website that wants proof gets it only for the master password", async () => {
	await withWindow(async ({ page, visit, click, type, text, answer }) => {
		await visit("?verify=required");
		await page.click("#use");
		await expect.poll(text).toContain("sure that it is you");
		await type("something else");
		await click("Sign in");
		await expect.poll(text).toContain("wrong");
		await type(PASSWORD);
		await click("Sign in");
		expect(await answer()).toEqual({ ...SIGNED_IN, isVerified: true });
	});
});

test("while it is locked, the window asks for the master password first", async () => {
	await withWindow(async ({ page, helper, visit, click, type, answer }) => {
		await helper.evaluate(
			(id) => window.client.lock(id),
			await accountId(helper),
		);
		await visit();
		await page.click("#use");
		await expect.poll(() => session(helper)).toBe("locked");
		await expect.poll(() => typeInto(type)).toBe(true);
		await click("Unlock");
		await click("Sign in");
		expect(await answer()).toEqual(SIGNED_IN);
	});
});

const typeInto = (type: Look["type"]) =>
	type(PASSWORD).then(
		() => true,
		() => false,
	);

test("a lost Runtime leaves no website waiting, and the passkey is still there", async () => {
	await withWindow(
		async ({ page, helper, visit, click, type, text, answer }) => {
			await visit();
			await browserHasPasskeys(page);
			await page.click("#use");
			await expect.poll(text).toContain("mira");
			const reloaded = helper.waitForEvent("load");
			await helper
				.evaluate(() => chrome.offscreen.closeDocument())
				.catch(() => undefined);
			await reloaded;
			// The browser has no passkey for it.
			expect(await answer()).toEqual({ error: "NotAllowedError" });

			await visit();
			await page.click("#use");
			await expect.poll(() => typeInto(type)).toBe(true);
			await click("Unlock");
			await click("Sign in");
			expect(await answer()).toEqual(SIGNED_IN);
		},
	);
});

test("a login goes from the window only into the page that somebody means", async () => {
	await withWindow(async ({ page, helper, text, click }) => {
		await helper.evaluate(
			async (accountId) => {
				const items = window.client.items(accountId);
				const vaultId = await new Promise<string>((resolve) => {
					const look = () => {
						const shown = items.getSnapshot();
						const vault =
							shown.state === "ready" ? shown.value.vaults[0] : undefined;
						if (vault) resolve(vault.vaultId);
					};
					items.subscribe(look);
					look();
				});
				for (const [title, url, username] of [
					["Leine Bank", "https://leine-bank.example", "4471 0082"],
					["Wolkenkiste", "https://wolkenkiste.example", "lena"],
				] as const)
					await window.client.createItem({
						accountId,
						vaultId,
						draft: {
							category: "login",
							data: {
								title,
								url,
								username,
								password: "never-shown",
								customFields: [],
								tags: [],
							},
						},
					});
			},
			await accountId(helper),
		);
		const port = new URL(website.url).port;
		const openOver = async (host: string, path = "") => {
			await page.goto(`http://${host}:${port}/${path}`);
			await page.bringToFront();
			await helper.evaluate(() => chrome.action.openPopup());
		};
		const close = async () => {
			await helper.evaluate(() =>
				chrome.extension.getViews({ type: "popup" })[0]?.close(),
			);
			await expect.poll(text).toBe("");
		};
		const typed = () =>
			page
				.locator("input")
				.evaluateAll((inputs) =>
					inputs.map((input) => (input as HTMLInputElement).value),
				);

		await openOver("leine-bank.example");
		await expect.poll(text).toContain("4471 0082");
		expect(await text()).not.toContain("never-shown");
		// It was saved with https, and this page has no encryption.
		expect(await text()).toContain("not encrypted");
		// This page has no field.
		expect(await text()).not.toContain("Fill in");
		await close();

		await openOver("leine-bank.example", "login");
		await click("Fill in");
		await expect.poll(typed).toEqual(["4471 0082", "never-shown"]);
		await expect.poll(text).toBe("");

		// The page shows its form only after the window has opened.
		await openOver("leine-bank.example", "late-login");
		await click("Fill in");
		await expect.poll(typed).toEqual(["4471 0082", "never-shown"]);
		await expect.poll(text).toBe("");

		await openOver("leine-bank-service.example", "login");
		await expect.poll(text).toContain("this may be a fake");
		expect(await text()).toContain("leine-bank-service.example");
		expect(await typed()).toEqual(["", ""]);
		await close();

		await openOver("zugvogel.example", "login");
		await expect.poll(text).toContain("Nothing for this page");
		await expect.poll(text).toContain("Last used");
		// Another login only after both addresses were seen.
		await click("Leine Bank");
		await click("Fill in here");
		await expect.poll(text).toContain("Does not belong to this page");
		expect(await typed()).toEqual(["", ""]);
		await click("Fill in anyway");
		await expect.poll(typed).toEqual(["4471 0082", "never-shown"]);
		await click("Add");
		await expect.poll(text).toBe("");

		await openOver("zugvogel.example", "login");
		await click("Fill in");
		await expect.poll(typed).toEqual(["4471 0082", "never-shown"]);
		await expect.poll(text).toBe("");
	});
});

test("another service of the same computer at home gets a login only after a question", async () => {
	await withWindow(async ({ page, helper, text, click }) => {
		const { port } = new URL(website.url);
		await expectItems(helper);
		await helper.evaluate(
			async ({ accountId, url }) => {
				const items = window.client.items(accountId).getSnapshot();
				if (items.state !== "ready") throw new Error("nothing is here");
				await window.client.createItem({
					accountId,
					vaultId: items.value.vaults[0]?.vaultId ?? "",
					draft: {
						category: "login",
						data: {
							title: "Photos at home",
							url,
							username: "at-home",
							password: "never-shown",
							customFields: [],
							tags: [],
						},
					},
				});
			},
			{ accountId: await accountId(helper), url: "http://nas.home:5000" },
		);
		const typed = () => page.locator("[name=user]").inputValue();
		await page.goto(`http://nas.home:${port}/login`);
		await page.bringToFront();
		await helper.evaluate(() => chrome.action.openPopup());
		await expect.poll(text).toContain("another service on this device");
		expect(await text()).toContain("nas.home:5000");
		await click("Photos at home");
		await click("Fill in here");
		await expect.poll(text).toContain("Does not belong to this page");
		// Without the ports both lines would say the same.
		expect(await text()).toContain("nas.home:5000");
		expect(await text()).toContain(`nas.home:${port}`);
		expect(await typed()).toBe("");
		await click("Fill in anyway");
		await expect.poll(typed).toBe("at-home");
		await helper.evaluate(() =>
			chrome.extension.getViews({ type: "popup" })[0]?.close(),
		);
	});
});

test("somebody shows the fields once, and then it works by itself in this page", async () => {
	await withWindow(async ({ page, helper, text, click }) => {
		const host = `leine-bank.example:${new URL(website.url).port}`;
		const openOver = async (path: string) => {
			await page.goto(`http://${host}/${path}`);
			await page.bringToFront();
			await helper.evaluate(() => chrome.action.openPopup());
		};
		const typed = () =>
			page
				.locator("input")
				.evaluateAll((inputs) =>
					inputs.map((input) => (input as HTMLInputElement).value),
				);
		const said = async () => {
			const frame = page.frames().find((it) => it.url().includes("list.html"));
			// It can close while somebody reads it.
			const text = frame?.locator("body").textContent();
			return (await text?.catch(() => "")) ?? "";
		};

		// Whoever changes their mind has given nothing away.
		await openOver("unclear");
		await expect.poll(text).toContain("cannot find the fields");
		await click("Show the fields");
		await expect.poll(text).toBe("");
		await expect.poll(said).toContain("the user name");
		await page.keyboard.press("Escape");
		await expect.poll(said).toBe("");
		await page.click("[name=one]");
		await page.click("[name=two]");
		expect(await typed()).toEqual(["", ""]);

		await openOver("unclear");
		await click("Show the fields");
		await expect.poll(said).toContain("the user name");
		await page.click("[name=one]");
		await expect.poll(said).toContain("the password");
		expect(await typed()).toEqual(["", ""]);
		await page.click("[name=two]");
		await expect.poll(typed).toEqual(["4471 0082", "never-shown"]);
		await expect.poll(said).toContain(`in this browser for ${host}`);
		await expect.poll(said).toBe("");

		await openOver("unclear");
		await click("Fill in");
		await expect.poll(typed).toEqual(["4471 0082", "never-shown"]);
		await expect.poll(text).toBe("");

		// The profile of the browser does not say where somebody has a login.
		const kept = await helper.evaluate(() => JSON.stringify(localStorage));
		expect(kept).not.toContain("unclear");

		await openOver("unclear?changed");
		await expect.poll(text).toContain("looks different than last time");
		expect(await typed()).toEqual(["", "", ""]);
		await helper.evaluate(() =>
			chrome.extension.getViews({ type: "popup" })[0]?.close(),
		);
	});
});

test("the list at a field fills in what a person has seen and clicked", async () => {
	const page = await browser.newPage();
	const { port } = new URL(website.url);
	const list = async () => {
		const find = () =>
			page.frames().find((it) => it.url().endsWith("/list.html"));
		await expect.poll(() => find() !== undefined).toBe(true);
		const frame = find();
		if (!frame) throw new Error("no list");
		return frame;
	};
	const typed = () =>
		page
			.locator("input")
			.evaluateAll((inputs) =>
				inputs.map((input) => (input as HTMLInputElement).value),
			);
	const login = `http://leine-bank.example:${port}/login`;
	await page.goto(login);
	await page.click("[name=user]");
	const row = (await list()).getByRole("menuitem");
	await expect(row).toContainText("4471 0082");
	await expect((await list()).locator("body")).not.toContainText("never-shown");
	// The list was not there long enough, and the pointer jumped onto it.
	await row.click();
	await expect(row).not.toContainText("Not encrypted");
	await page.waitForTimeout(800);
	await row.click();
	// It was saved with https, and this page has no encryption.
	await expect(row).toContainText("Not encrypted");
	expect(await typed()).toEqual(["", ""]);
	await row.click();
	await expect.poll(typed).toEqual(["4471 0082", "never-shown"]);
	await expect.poll(() => page.frames().length).toBe(1);

	// The website makes the list see-through, to put it over something of its own.
	await page.goto(`http://workshop.localhost:${port}/login`);
	await page.goto(login);
	await page.click("[name=user]");
	await expect((await list()).getByRole("menuitem")).toBeVisible();
	await page.evaluate(() => {
		const host = document.querySelector<HTMLElement>("[popover]");
		host?.style.setProperty("opacity", "0.05");
	});
	await page.waitForTimeout(800);
	const hidden = (await list()).getByRole("menuitem");
	await hidden.hover();
	await page.waitForTimeout(400);
	for (let n = 0; n < 3; n++) await hidden.click();
	await expect(hidden).not.toContainText("Not encrypted");
	expect(await typed()).toEqual(["", ""]);

	// The website puts a picture of its own on top, and lets the click through.
	await page.goto(login);
	await page.click("[name=user]");
	const below = (await list()).getByRole("menuitem");
	await expect(below).toBeVisible();
	await page.evaluate(() => {
		const picture = document.createElement("div");
		picture.popover = "manual";
		picture.textContent = "You have won";
		picture.style.cssText =
			"inset:0;width:100vw;height:100vh;border:0;background:#fff;pointer-events:none";
		document.body.append(picture);
		picture.showPopover();
	});
	await below.hover();
	await page.waitForTimeout(800);
	for (let n = 0; n < 3; n++) await below.click();
	expect(await below.textContent()).not.toContain("Not encrypted");
	expect(await typed()).toEqual(["", ""]);

	// Whoever writes at once does not want it, also when it is on its way.
	await page.goto(login);
	await page.click("[name=user]");
	await page.keyboard.type("mira");
	await page.waitForTimeout(1_000);
	expect(page.frames().length).toBe(1);
	await page.click("[name=password]");
	await expect((await list()).getByRole("menuitem")).toBeVisible();

	// With the keys: from the field into the list, back, and again.
	await page.goto(login);
	await page.click("[name=user]");
	const keyed = (await list()).getByRole("menuitem");
	await expect(keyed).toBeVisible();
	await page.keyboard.press("ArrowDown");
	await expect(keyed).toBeFocused();
	// More than once, because nothing of the list may stay behind.
	for (let n = 0; n < 5; n++) {
		await page.keyboard.press("Escape");
		await expect.poll(() => page.frames().length).toBe(1);
		await expect(page.locator("[name=user]")).toBeFocused();
		await page.keyboard.press("ArrowDown");
		const back = (await list()).getByRole("menuitem");
		await expect(back).toBeVisible();
		await page.keyboard.press("ArrowDown");
		await expect(back).toBeFocused();
	}
	await page.keyboard.press("Escape");
	await expect.poll(() => page.frames().length).toBe(1);
	await page.keyboard.press("ArrowDown");
	const again = (await list()).getByRole("menuitem");
	await expect(again).toBeVisible();
	await page.waitForTimeout(800);
	await page.keyboard.press("ArrowDown");
	await page.waitForTimeout(300);
	await page.keyboard.press("Enter");
	await expect(again).toContainText("Not encrypted");
	await page.keyboard.press("Enter");
	await expect.poll(typed).toEqual(["4471 0082", "never-shown"]);

	// The website puts the same page into a frame of its own.
	await page.goto(login);
	const url = new URL("/list.html", windowUrl).href;
	await page.evaluate((url) => {
		const frame = document.createElement("iframe");
		frame.onload = () => frame.contentWindow?.postMessage("guess", "*");
		frame.src = url;
		document.body.append(frame);
	}, url);
	await page.waitForTimeout(500);
	// Its address outside is another one, so the browser does not even open it.
	expect(page.frames().map((it) => it.url())).not.toContain(url);
	await page.close();
});

test("the keys and the right mouse button fill in, and whatever is unclear is asked first", async () => {
	await withWindow(async ({ page, helper, text }) => {
		const { port } = new URL(website.url);
		const at = (host: string, path: string) =>
			page.goto(`http://${host}:${port}/${path}`);
		await expectItems(helper);
		const add = async (username: string) =>
			helper.evaluate(
				async ({ accountId, url, username }) => {
					const items = window.client.items(accountId).getSnapshot();
					if (items.state !== "ready") throw new Error("nothing is here");
					await window.client.createItem({
						accountId,
						vaultId: items.value.vaults[0]?.vaultId ?? "",
						draft: {
							category: "login",
							data: {
								title: `Boat club ${username}`,
								url,
								username,
								password: "never-shown",
								customFields: [],
								tags: [],
							},
						},
					});
				},
				{
					accountId: await accountId(helper),
					url: `http://boat.localhost:${port}`,
					username,
				},
			);
		// What the browser says when somebody presses the keys or chooses in its menu.
		const say = async (menuItemId?: string) => {
			const [worker] = browser.serviceWorkers();
			await page.bringToFront();
			await worker?.evaluate(async (menuItemId) => {
				const [tab] = await chrome.tabs.query({
					active: true,
					lastFocusedWindow: true,
				});
				type Said = { dispatch(...what: unknown[]): void };
				const { commands, contextMenus } = chrome;
				if (menuItemId === undefined)
					(commands.onCommand as unknown as Said).dispatch("fill-in", tab);
				else
					(contextMenus.onClicked as unknown as Said).dispatch(
						{ menuItemId, frameId: 0 },
						tab,
					);
			}, menuItemId);
		};
		const typed = () =>
			page
				.locator("input")
				.evaluateAll((inputs) =>
					inputs.map((input) => (input as HTMLInputElement).value),
				);
		const said = async () => {
			const frame = page.frames().find((it) => it.url().includes("list.html"));
			const words = frame?.locator("body").textContent();
			return (await words?.catch(() => "")) ?? "";
		};
		const frameOf = () =>
			page.frames().find((it) => it.url().includes("list.html"));
		const menuAt = (field: string) => page.click(field, { button: "right" });

		await add("mira");
		await at("boat.localhost", "login");
		await say();
		await expect.poll(typed).toEqual(["mira", "never-shown"]);

		// Nobody can read there what a field is for. Somebody says it with the menu.
		await at("boat.localhost", "unclear");
		await menuAt("[name=two]");
		await say("password");
		await expect.poll(typed).toEqual(["", "never-shown"]);
		await menuAt("[name=one]");
		await say("newPassword");
		await expect.poll(said).toContain("16 characters");
		expect(await typed()).toEqual(["", "never-shown"]);

		// The form where the list stands gets it, with the mouse and with the keys.
		for (const withKeys of [false, true]) {
			await at("boat.localhost", "two");
			await page.click("[name=client]");
			await expect.poll(said).toContain("mira");
			await page.waitForTimeout(800);
			if (withKeys) {
				await page.keyboard.press("ArrowDown");
				await page.waitForTimeout(300);
				await page.keyboard.press("Enter");
			} else {
				const list = page.frames().find((it) => it.url().includes("list.html"));
				await list?.getByRole("menuitem").hover();
				await page.waitForTimeout(300);
				await list?.getByRole("menuitem").click();
			}
			await expect.poll(typed).toEqual(["", "", "mira", "never-shown"]);
		}

		// For a single value with two logins somebody says whose it is.
		await add("karla");
		await at("boat.localhost", "login");
		await menuAt("[name=user]");
		await say("userName");
		await expect.poll(said).toContain("karla");
		expect(await typed()).toEqual(["", ""]);
		const frame = page.frames().find((it) => it.url().includes("list.html"));
		const row = frame?.getByRole("menuitem").filter({ hasText: "karla" });
		await row?.hover();
		await page.waitForTimeout(800);
		await row?.click();
		await expect.poll(typed).toEqual(["karla", ""]);

		// Whoever writes finds it, and Enter is theirs again. In an empty field it takes the first one.
		const rows = () => frameOf()?.getByRole("menuitem");
		await at("boat.localhost", "login");
		await page.click("[name=user]");
		await expect.poll(() => rows()?.count()).toBe(2);
		await page.keyboard.type("mir");
		await expect.poll(() => rows()?.count()).toBe(1);
		await expect.poll(said).toContain("mira");
		await page.keyboard.type("x");
		await expect.poll(said).toBe("");
		await page.keyboard.press("Backspace");
		await expect.poll(said).toContain("mira");
		expect(await typed()).toEqual(["mir", ""]);
		await at("boat.localhost", "login");
		await page.click("[name=user]");
		await expect.poll(() => rows()?.count()).toBe(2);
		// Too early is no choice, and the form does not go anywhere.
		await page.keyboard.press("Enter");
		expect(await typed()).toEqual(["", ""]);
		await page.waitForTimeout(800);
		await page.keyboard.press("Enter");
		await expect.poll(typed).toEqual(["karla", "never-shown"]);

		// This page has no encryption, and the login was saved with it.
		await at("leine-bank.example", "login");
		await say();
		await expect.poll(said).toContain("4471 0082");
		expect(await typed()).toEqual(["", ""]);

		// There is nothing for this page. The window opens.
		await at("nobody.localhost", "login");
		await say();
		await expect.poll(text).not.toBe("");
		expect(await typed()).toEqual(["", ""]);
		await helper.evaluate(() =>
			chrome.extension.getViews({ type: "popup" })[0]?.close(),
		);
	});
});

test("only what a person types finds something in the list, and only a login", async () => {
	await withWindow(async ({ page, helper }) => {
		const { port } = new URL(website.url);
		const own = `http://rowing.localhost:${port}`;
		await expectItems(helper);
		await helper.evaluate(
			async ({ accountId, url }) => {
				const items = window.client.items(accountId).getSnapshot();
				if (items.state !== "ready") throw new Error("nothing is here");
				const [vault] = items.value.vaults;
				const place = { accountId, vaultId: vault?.vaultId ?? "" };
				const none = { customFields: [], tags: [] };
				const login = { title: "Rowing", url, username: "mira", ...none };
				const street = "Uferweg 3";
				const home = {
					id: "1",
					street,
					city: "",
					state: "",
					zip: "",
					country: "",
				};
				const person = {
					title: "At home",
					addresses: [home],
					phoneNumbers: [],
				};
				await window.client.createItem({
					...place,
					draft: {
						category: "login",
						data: { ...login, password: "never-shown" },
					},
				});
				await window.client.createItem({
					...place,
					draft: { category: "identity", data: { ...person, ...none } },
				});
			},
			{ accountId: await accountId(helper), url: own },
		);
		const list = () =>
			page.frames().find((it) => it.url().includes("list.html"));
		const isThere = (text: string) =>
			expect
				.poll(async () => (await list()?.locator("body").textContent()) ?? "")
				.toContain(text);
		const isGone = () => expect.poll(() => page.frames().length).toBe(1);
		const openAt = async (path: string, field: string, text: string) => {
			await page.goto(`${own}/${path}`);
			await page.click(`[name=${field}]`);
			await isThere(text);
		};
		const openLogin = () => openAt("login", "user", "mira");
		/** The page writes into its field, and looks whether anything of Bittery stands below it then. */
		const write = (name: string, text: string) =>
			page.evaluate(
				async ([name = "", text = ""]) => {
					const field = document.querySelector<HTMLInputElement>(
						`[name=${name}]`,
					);
					if (!field) throw new Error("no field");
					field.select();
					document.execCommand("insertText", false, text);
					await new Promise((resolve) => setTimeout(resolve, 700));
					const { left, bottom } = field.getBoundingClientRect();
					return document
						.elementsFromPoint(left + 20, bottom + 25)
						.some((it) => it.matches("[popover]"));
				},
				[name, text],
			);
		const seen: Record<string, boolean> = {};
		for (const guess of ["mir", "rowing", "personal", "nobody"]) {
			await openLogin();
			seen[guess] = await write("user", guess);
		}
		for (const guess of ["ufer", "nowhere"]) {
			await openAt("checkout", "street", "Uferweg 3");
			seen[guess] = await write("street", guess);
		}
		expect(Object.values(seen)).toEqual(Array(6).fill(false));

		// The page puts something before the letter that somebody types, or after it.
		for (const type of ["keydown", "keyup"]) {
			await openLogin();
			await page.evaluate((type) => {
				const field = document.querySelector<HTMLInputElement>("[name=user]");
				field?.addEventListener(type, () => {
					if (type === "keydown") field.value = "mi";
					else document.execCommand("insertText", false, "ira");
				});
			}, type);
			await page.keyboard.press(type === "keydown" ? "r" : "m");
			await isGone();
		}
		// Whatever comes in one piece is no typing either.
		await openLogin();
		await page.keyboard.insertText("mira");
		await isGone();

		await openLogin();
		await page.keyboard.type("mix");
		await isGone();
		await page.keyboard.press("Backspace");
		await isThere("mira");
		await page.keyboard.type("r");
		await isThere("mira");
		await page.keyboard.press("ControlOrMeta+a");
		await page.keyboard.type("m");
		await isThere("mira");
		await page.keyboard.press("Backspace");
		await isThere("mira");
	});
});

test("a login gets its one-time codes from the QR code of the page", async () => {
	await withWindow(async ({ page, helper, text, click }) => {
		const { port } = new URL(website.url);
		const own = `http://cloud.localhost:${port}`;
		await expectItems(helper);
		await helper.evaluate(
			async ({ accountId, url }) => {
				const items = window.client.items(accountId).getSnapshot();
				if (items.state !== "ready") throw new Error("nothing is here");
				for (const [title, username] of [
					["Cloud work", "karla@example.com"],
					["Cloud", "mira@example.com"],
				] as const)
					await window.client.createItem({
						accountId,
						vaultId: items.value.vaults[0]?.vaultId ?? "",
						draft: {
							category: "login",
							data: {
								title,
								url,
								username,
								password: "never-shown",
								customFields: [],
								tags: [],
							},
						},
					});
			},
			{ accountId: await accountId(helper), url: own },
		);
		const list = () =>
			page.frames().find((it) => it.url().endsWith("/list.html"));
		const words = async () =>
			(await list()
				?.locator("body")
				.innerText()
				.catch(() => "")) ?? "";
		const press = async (name: string) => {
			const button = list()?.locator("button", { hasText: name });
			await button?.hover();
			await page.waitForTimeout(800);
			await button?.click();
		};
		const code = page.locator("[name=code]");
		const setUp = "Set up one-time codes";

		await page.goto(`${own}/security/without`);
		await code.click();
		await expect.poll(words).toContain(setUp);
		await press(setUp);
		await expect.poll(words).toContain("no QR code");

		await page.goto(`${own}/security`);
		await code.click();
		await expect.poll(words).toContain(setUp);
		await press(setUp);
		await expect.poll(words).toContain("Goes to");
		// The page says whose code it is, and nothing is saved yet.
		await expect(
			list()?.getByRole("radio", { name: "mira@example.com" }) ?? code,
		).toBeChecked();
		await expect(code).toHaveValue("");
		await press("Set up");
		await expect(code).toHaveValue(/^\d{6}$/);
		await expect.poll(list).toBeUndefined();
		const withCodes = await helper.evaluate(
			(accountId) => {
				const items = window.client.items(accountId).getSnapshot();
				if (items.state !== "ready") return [];
				return items.value.items.flatMap(({ data, hasTotp }) =>
					hasTotp && data.category === "login" && data.data.title === "Cloud"
						? [data.data.username]
						: [],
				);
			},
			await accountId(helper),
		);
		expect(withCodes).toEqual(["mira@example.com"]);

		// From now on it is there like anywhere else.
		await page.goto(`${own}/security`);
		await code.click();
		await expect.poll(words).toContain("mira@example.com");
		expect(await words()).not.toContain(setUp);

		await page.keyboard.press("Escape");
		await helper.evaluate(() => chrome.action.openPopup());
		await click("Cloud");
		await expect.poll(text).toContain("Fill in");
		await click("Cloud work");
		await expect.poll(text).not.toContain("Fill in");
		await click("New");
		await expect.poll(text).toContain("New login");
		expect(await text()).not.toContain("Save and fill in");
		await helper.evaluate(() =>
			chrome.extension.getViews({ type: "popup" })[0]?.close(),
		);
	});
});

test("one choice is enough for a sign-in over three pages, and only there", async () => {
	const { port } = new URL(website.url);
	const own = `http://steps.localhost:${port}`;
	const helper = await openWindow();
	await expect.poll(() => session(helper)).toBe("unlocked");
	await expectItems(helper);
	await helper.evaluate(
		async ({ accountId, url }) => {
			const items = window.client.items(accountId).getSnapshot();
			if (items.state !== "ready") throw new Error("nothing is here");
			await window.client.createItem({
				accountId,
				vaultId: items.value.vaults[0]?.vaultId ?? "",
				draft: {
					category: "login",
					data: {
						title: "Three steps",
						url,
						username: "mira",
						password: "second page",
						totpSecret: "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ",
						customFields: [],
						tags: [],
					},
				},
			});
		},
		{ accountId: await accountId(helper), url: own },
	);
	const page = await browser.newPage();
	const choose = async () => {
		await page.goto(`${own}/steps/name`);
		await page.click("[name=user]");
		const find = () =>
			page.frames().find((it) => it.url().endsWith("/list.html"));
		await expect.poll(() => find() !== undefined).toBe(true);
		const row = find()?.getByRole("menuitem");
		if (!row) throw new Error("no list");
		await row.hover();
		await page.waitForTimeout(800);
		await row.click();
		await expect(page.locator("[name=user]")).toHaveValue("mira");
	};
	const password = page.locator("[name=password]");

	await choose();
	await page.click("button");
	await expect(password).toHaveValue("second page");
	await page.click("button");
	await expect(page.locator("[name=code]")).toHaveValue(/^\d{6}$/);

	// The page says that somebody else signs in.
	await choose();
	await page.goto(`${own}/steps/password?user=karla`);
	await page.waitForTimeout(1_500);
	await expect(password).toHaveValue("");

	// Another website came in between.
	await choose();
	await page.goto(`http://stranger.localhost:${port}/steps/password`);
	await page.waitForTimeout(1_500);
	await expect(password).toHaveValue("");
	await page.goto(`${own}/steps/password`);
	await page.waitForTimeout(1_500);
	await expect(password).toHaveValue("");

	// An embedded page is not the page.
	await choose();
	await page.goto(`${own}/steps/embedded`);
	await page.waitForTimeout(1_500);
	const embedded = page.frameLocator("iframe").locator("[name=password]");
	await expect(embedded).toHaveValue("");
	await page.close();
	await helper.close();
});

test("a website that names another one still gets only what is its own", async () => {
	const page = await browser.newPage();
	const { port } = new URL(website.url);
	await page.goto(`http://stranger.localhost:${port}/claim`);
	const root = page.locator("html[data-result]");
	await expect(root).toBeAttached();
	const nothing = { closed: true, answers: [] };
	expect(
		JSON.parse((await root.getAttribute("data-result")) ?? ""),
	).toStrictEqual({
		list: nothing,
		fill: nothing,
		passkey: { closed: false, answers: [{ type: "browser" }] },
	});
	await page.close();
});

test("a locked list leads to the window, and has the logins afterwards", async () => {
	await withWindow(async ({ page, helper, visit, text, click, type }) => {
		await helper.evaluate(
			(id) => window.client.lock(id),
			await accountId(helper),
		);
		await expect.poll(() => session(helper)).toBe("locked");
		await visit("login");
		await page.click("[name=user]");
		const find = () =>
			page.frames().find((it) => it.url().endsWith("/list.html"));
		await expect.poll(() => find() !== undefined).toBe(true);
		const unlockIt = find()?.getByRole("button", { name: "Unlock" });
		await unlockIt?.hover();
		await page.waitForTimeout(800);
		await unlockIt?.click();
		await expect.poll(text).toContain("Hello, Mira");
		await expect.poll(find).toBeUndefined();
		await type(PASSWORD);
		await click("Unlock");
		await expect.poll(() => session(helper)).toBe("unlocked");
		// They go on where they were, and the window is out of the way.
		await expect.poll(text).toBe("");
		await expect.poll(find).toBeDefined();
		await expect(page.locator("[name=user]")).toBeFocused();
	});
});

/** Somebody types a login into a website and answers the question about it. */
function signingIn(page: Page, helper: Page) {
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
		signIn: async (password: string, host = "kornblume") => {
			await page.goto(`http://${host}.localhost:${port}/login`);
			await page.fill("[name=user]", "mira@example.com");
			await page.fill("[name=password]", password);
			await page.keyboard.press("Escape");
			await page.click("button");
			await page.waitForURL("**/session**");
		},
		answer: async (name: string) => {
			await expect.poll(() => card() !== undefined).toBe(true);
			const button = card()?.getByRole("button", { name, exact: true });
			await button?.hover();
			await page.waitForTimeout(800);
			await button?.click();
		},
		/** The names and passwords of the logins that are called like this. */
		saved: async (title = "Kornblume") =>
			helper.evaluate(
				async ({ accountId, title }) => {
					const items = window.client.items(accountId).getSnapshot();
					if (items.state !== "ready") return [];
					return items.value.items.flatMap(({ data, deletedAt }) =>
						data.category === "login" && data.data.title === title && !deletedAt
							? [[data.data.username, data.data.password]]
							: [],
					);
				},
				{ accountId: await accountId(helper), title },
			),
	};
}

test("after signing in it asks once whether to save what is new", async () => {
	const helper = await openWindow();
	const page = await browser.newPage();
	const { card, words, signIn, answer, saved } = signingIn(page, helper);
	await signIn("first secret");
	await expect.poll(words).toContain("Save login?");
	expect(await words()).toContain("only for you");
	expect(await words()).not.toContain("first secret");
	expect(await page.content()).not.toContain("mira@example.com");
	await answer("Not now");
	await expect.poll(card).toBeUndefined();
	await page.waitForTimeout(1_500);
	expect(card()).toBeUndefined();
	expect(await saved()).toEqual([]);

	await signIn("first secret");
	await answer("Save");
	await expect.poll(saved).toEqual([["mira@example.com", "first secret"]]);
	await expect.poll(words).toContain("Saved in Personal");
	await answer("Undo");
	await expect.poll(saved).toEqual([]);
	await expect.poll(card).toBeUndefined();
	await signIn("first secret");
	await answer("Save");
	await expect.poll(saved).toEqual([["mira@example.com", "first secret"]]);

	await signIn("second secret");
	await answer("Change");
	await expect.poll(saved).toEqual([["mira@example.com", "second secret"]]);
	await answer("Undo");
	await expect.poll(saved).toEqual([["mira@example.com", "first secret"]]);
	await signIn("second secret");
	await answer("Change");
	await expect.poll(saved).toEqual([["mira@example.com", "second secret"]]);
	// Nobody takes it back, so the note goes by itself.
	await expect.poll(card, { timeout: 15_000 }).toBeUndefined();

	// It is known now.
	await signIn("second secret");
	await page.waitForTimeout(2_500);
	expect(card()).toBeUndefined();
	await page.close();
	await helper.close();
});

test("somebody new signs in over two pages, and nobody else's login is touched", async () => {
	await withWindow(async ({ page, helper }) => {
		const { signIn, words, answer, saved } = signingIn(page, helper);
		const { port } = new URL(website.url);
		await signIn("one", "segelclub");
		await expect.poll(words).toContain("mira@example.com");
		await answer("Save");
		await expect.poll(words).toContain("Saved in Personal");
		await page.goto(`http://segelclub.localhost:${port}/steps/name`);
		await page.fill("[name=user]", "new.person");
		await page.keyboard.press("Escape");
		await page.click("button");
		await page.waitForURL("**/steps/password**");
		// This page does not say who it is.
		await page.evaluate(() => document.querySelector("[name=user]")?.remove());
		await page.fill("[name=password]", "two");
		await page.keyboard.press("Escape");
		await page.click("button");
		await expect.poll(words).toContain("new.person");
		await answer("Save");
		await expect.poll(words).toContain("Saved in Personal");
		const all = await saved("Segelclub");
		expect(all.sort()).toEqual([
			["mira@example.com", "one"],
			["new.person", "two"],
		]);
	});
});

test("a strong password is saved by itself, but only once the website has taken it", async () => {
	await withWindow(async ({ page, helper, text, click }) => {
		const { card, words, answer, saved } = signingIn(page, helper);
		const { port } = new URL(website.url);
		const join = async (path: string) => {
			await page.goto(`http://radrunde.localhost:${port}/${path}`);
			await page.fill("[name=email]", "mira@example.com");
			await page.click("[name=password]");
			await expect.poll(() => card() !== undefined).toBe(true);
			const row = card()?.getByRole("menuitem");
			// The field takes no more.
			await expect.poll(words).toContain("12 characters");
			await row?.hover();
			await page.waitForTimeout(800);
			await row?.click();
			const password = page.locator("[name=password]");
			await expect(password).toHaveValue(/^.{12}$/);
			const made = await password.inputValue();
			await expect(page.locator("[name=again]")).toHaveValue(made);
			await page.click("button");
			await page.waitForLoadState();
			return made;
		};

		const refused = await join("join?refused");
		await page.waitForTimeout(2_500);
		expect(card()).toBeUndefined();
		expect(await saved("Radrunde")).toEqual([]);
		// Nobody is left without it.
		await page.bringToFront();
		await helper.evaluate(() => chrome.action.openPopup());
		await click("Make a password");
		await expect.poll(text).toContain(refused);
		expect(await text()).toContain("Use on the page");
		await helper.evaluate(() =>
			chrome.extension.getViews({ type: "popup" })[0]?.close(),
		);

		const made = await join("join");
		await expect.poll(words).toContain("Saved in Personal");
		expect(await saved("Radrunde")).toEqual([["mira@example.com", made]]);
		await answer("Change");
		await expect.poll(words).toContain("Which vault?");
		await answer("Save");
		await expect.poll(words).toContain("Saved in Personal");
		await answer("Undo");
		await expect.poll(() => saved("Radrunde")).toEqual([]);
	});
});

test("where somebody never wants it, nobody asks", async () => {
	const helper = await openWindow();
	const page = await browser.newPage();
	const { card, signIn, answer } = signingIn(page, helper);
	await signIn("a secret", "wanderweg");
	await answer("Never for this page");
	await expect.poll(card).toBeUndefined();
	await signIn("another secret", "wanderweg");
	await page.waitForTimeout(2_500);
	expect(card()).toBeUndefined();
	const quiet = await helper.evaluate(
		(id) => window.client.quietWebsites(id),
		await accountId(helper),
	);
	expect(quiet).toEqual([
		`http://wanderweg.localhost:${new URL(website.url).port}`,
	]);
	await page.close();
	await helper.close();
});

test("what somebody typed while it was locked waits until it is open", async () => {
	await withWindow(async ({ page, helper, text, click, type }) => {
		const { card, words, signIn, answer, saved } = signingIn(page, helper);
		await helper.evaluate(
			(id) => window.client.lock(id),
			await accountId(helper),
		);
		await expect.poll(() => session(helper)).toBe("locked");
		await signIn("third secret");
		await expect.poll(words).toContain("Save login?");
		await answer("Unlock");
		await expect.poll(text).toContain("Hello, Mira");
		await type(PASSWORD);
		await click("Unlock");
		await expect.poll(() => session(helper)).toBe("unlocked");
		await helper.evaluate(() =>
			chrome.extension.getViews({ type: "popup" })[0]?.close(),
		);
		// Unlocking alone changes nothing. The question is there again, and knows more now.
		await expect.poll(words).toContain("Change password?");
		expect(await saved()).toEqual([["mira@example.com", "second secret"]]);
		await answer("Change");
		await expect.poll(saved).toEqual([["mira@example.com", "third secret"]]);
		await expect.poll(card, { timeout: 15_000 }).toBeUndefined();
	});
});

test("with several logins the person says which one gets the new password", async () => {
	const helper = await openWindow();
	const page = await browser.newPage();
	const { card, words, signIn, answer, saved } = signingIn(page, helper);
	const { port } = new URL(website.url);
	await expectItems(helper);
	await helper.evaluate(
		async ({ accountId, url }) => {
			const items = window.client.items(accountId).getSnapshot();
			if (items.state !== "ready") throw new Error("nothing is here");
			await window.client.createItem({
				accountId,
				vaultId: items.value.vaults[0]?.vaultId ?? "",
				draft: {
					category: "login",
					data: {
						title: "Kornblume for two",
						url,
						username: "mira@example.com",
						password: "shared secret",
						customFields: [],
						tags: [],
					},
				},
			});
		},
		{
			accountId: await accountId(helper),
			url: `http://kornblume.localhost:${port}`,
		},
	);
	await signIn("fourth secret");
	await expect.poll(words).toContain("Which login do you mean?");
	const change = card()?.getByRole("button", { name: "Change", exact: true });
	expect(await change?.isDisabled()).toBe(true);
	await card()?.getByRole("radio").nth(1).check();
	await answer("Change");
	const all = async () => [
		...(await saved()).flat(),
		...(await saved("Kornblume for two")).flat(),
	];
	// One of the two, and nothing else.
	await expect
		.poll(
			async () => (await all()).filter((it) => it === "fourth secret").length,
		)
		.toBe(1);
	expect(
		(await all()).filter((it) =>
			["third secret", "shared secret"].includes(String(it)),
		),
	).toHaveLength(1);
	await page.close();
	await helper.close();
});

test("a server that asks before its page gets only what somebody gives it", async () => {
	await withWindow(async ({ page, helper, text, click, type }) => {
		const { port } = new URL(website.url);
		const at = (host: string, path = "staff") =>
			`http://${host}.localhost:${port}/${path}`;
		const { saved, words } = signingIn(page, helper);
		await expectItems(helper);
		const add = async (host: string, title: string, password: string) =>
			helper.evaluate(
				async ({ accountId, url, title, password }) => {
					const items = window.client.items(accountId).getSnapshot();
					if (items.state !== "ready") throw new Error("nothing is here");
					await window.client.createItem({
						accountId,
						vaultId: items.value.vaults[0]?.vaultId ?? "",
						draft: {
							category: "login",
							data: {
								title,
								url,
								username: "agency",
								password,
								customFields: [],
								tags: [],
							},
						},
					});
				},
				{ accountId: await accountId(helper), url: at(host), title, password },
			);
		const heading = page.getByRole("heading", { name: "Only for staff" });
		const knocks = (host: string) =>
			website.knocks.filter((it) => it.startsWith(`${host}.localhost `));
		await page.bringToFront();

		// Refused: it goes there once, and somebody can correct it.
		await add("stage", "Stage", "old");
		const first = page.goto(at("stage"));
		await expect.poll(text).toContain("before it shows the page");
		expect(await text()).toContain("agency");
		expect(await text()).not.toContain("old");
		expect(knocks("stage")).toEqual(["stage.localhost "]);
		const focus = () =>
			helper.evaluate(() => {
				const [view] = chrome.extension.getViews({ type: "popup" });
				const at = view?.document.activeElement;
				return at?.getAttribute("role") ?? at?.closest("button")?.textContent;
			});
		await expect.poll(focus).toBe("Sign in");
		await click("Sign in");
		await expect.poll(text).toContain("This login no longer works");
		expect(knocks("stage")).toHaveLength(2);
		expect(await saved("Stage")).toEqual([["agency", "old"]]);
		await type("right", "[name=password]");
		await page.waitForTimeout(600);
		await click("Change and sign in");
		await first;
		await expect(heading).toBeVisible();
		await expect.poll(text).toBe("");
		await expect.poll(() => saved("Stage")).toEqual([["agency", "right"]]);
		await expect.poll(words).toContain("Saved in Personal");

		// A new one is saved only after the server has taken it.
		const second = page.goto(at("fresh"));
		await expect.poll(text).toContain("before it shows the page");
		await type("agency", "[name=username]");
		await type("wrong", "[name=password]");
		await page.waitForTimeout(600);
		await click("Sign in");
		await expect.poll(text).toContain("Nothing has been saved");
		expect(await saved("Fresh")).toEqual([]);
		await type("right", "[name=password]");
		await page.waitForTimeout(600);
		await click("Sign in");
		await second;
		await expect(heading).toBeVisible();
		await expect.poll(() => saved("Fresh")).toEqual([["agency", "right"]]);

		// By itself from now on, also for another area of the same server.
		await add("own", "Own", "right");
		const third = page.goto(at("own"));
		await expect.poll(text).toContain("Sign in by itself");
		await helper.evaluate(() => {
			const [view] = chrome.extension.getViews({ type: "popup" });
			const byItself =
				view?.document.querySelector<HTMLElement>("[role=switch]");
			byItself?.focus();
			byItself?.click();
		});
		await page.waitForTimeout(600);
		expect(await focus()).toBe("switch");
		await click("Sign in");
		await third;
		await expect(heading).toBeVisible();
		await expect.poll(text).toBe("");
		await page.goto(at("own", "staff/again"));
		await expect(heading).toBeVisible();
		expect(await text()).toBe("");

		// It lets somebody in and sends them on to another server, which asks as well.
		await add("next", "Next", "right");
		const fourth = page.goto(at("own", "staff/moved?to=next"));
		await expect.poll(text).toContain("next.localhost");
		// Whatever belongs to the first server is over by now.
		await page.waitForTimeout(1_500);
		await click("Sign in");
		await fourth;
		await expect(heading).toBeVisible();
		expect(page.url()).toBe(at("next"));
		await expect.poll(text).toBe("");

		// A picture in another page opens nothing and gets nothing, although there is a login for it.
		await add("late", "Late", "right");
		await page.goto(at("shop", "picture"));
		await expect.poll(() => knocks("late")).toEqual(["late.localhost "]);
		await page.waitForTimeout(1_000);
		expect(await text()).toBe("");
		expect(knocks("late")).toHaveLength(1);

		// While it is locked the browser asks. From the window somebody signs in all the same.
		await helper.evaluate(
			(id) => window.client.lock(id),
			await accountId(helper),
		);
		await expect.poll(() => session(helper)).toBe("locked");
		await page.goto(at("late")).catch(() => {});
		expect(await text()).toBe("");
		expect(knocks("late").every((it) => it.endsWith(" "))).toBe(true);
		await unlock(helper);
		await expect.poll(() => session(helper)).toBe("unlocked");
		await helper.evaluate(() => chrome.action.openPopup());
		await click("Sign in");
		await expect(heading).toBeVisible();
		await expect.poll(text).toBe("");
	});
});

test("a copied password leaves the clipboard after the window has closed", async () => {
	await withWindow(async ({ page, helper, visit, text, click, type }) => {
		await browser.grantPermissions(["clipboard-read"], {
			origin: new URL(website.url).origin,
		});
		const copied = () => page.evaluate(() => navigator.clipboard.readText());
		await visit();
		await page.bringToFront();
		await helper.evaluate(() => chrome.action.openPopup());
		// It is not among the ones used last, and not for this page.
		await expect.poll(text).toContain("Last used");
		await type("Leine Bank", "header input");
		await click("Leine Bank");
		const press = (shiftKey: boolean) =>
			helper.evaluate((shiftKey) => {
				const [view] = chrome.extension.getViews({ type: "popup" });
				const keys = { code: "KeyC", metaKey: true, shiftKey, bubbles: true };
				view?.document.body.dispatchEvent(new KeyboardEvent("keydown", keys));
			}, shiftKey);
		await expect
			.poll(async () => {
				await press(false);
				return copied();
			})
			.toBe("4471 0082");
		await press(true);
		await expect.poll(copied).toBe("never-shown");
		await click("Copy Username");
		await expect.poll(copied).toBe("4471 0082");
		await click("Copy Password");
		await expect.poll(copied).toBe("never-shown");
		await helper.evaluate(() =>
			chrome.extension.getViews({ type: "popup" })[0]?.close(),
		);
		await expect.poll(text).toBe("");
		// It opens again at the same login, although that one is not for this page.
		await helper.evaluate(() => chrome.action.openPopup());
		await click("Copy Username");
		await expect.poll(copied).toBe("4471 0082");
		const marked = () =>
			helper.evaluate(() => {
				const [view] = chrome.extension.getViews({ type: "popup" });
				const sign = view?.document.querySelector("[data-next]");
				return sign?.closest("li")?.textContent ?? "";
			});
		await expect.poll(marked).toContain("Password");
		await click("Copy Password");
		await expect.poll(copied).toBe("never-shown");
		await helper.evaluate(() =>
			chrome.extension.getViews({ type: "popup" })[0]?.close(),
		);
		await expect.poll(text).toBe("");
		await expect.poll(copied, { timeout: 35_000 }).toBe("");
	});
});

test("somebody creates a login for the page, changes it and throws it away", async () => {
	await withWindow(async ({ page, helper, text, click, type }) => {
		const { port } = new URL(website.url);
		const open = async () => {
			await page.goto(`http://workshop.localhost:${port}/login`);
			await page.bringToFront();
			await helper.evaluate(() => chrome.action.openPopup());
		};
		const typed = () =>
			page
				.locator("input")
				.evaluateAll((inputs) =>
					inputs.map((input) => (input as HTMLInputElement).value),
				);
		await open();
		await click("Create login");
		await type("Draft", "#title");
		await click("Back");
		await expect.poll(text).toContain("Discard the new item?");
		await click("Keep editing");
		await click("Cancel");
		await click("Discard");
		await click("Create login");
		// The website stands there already, and has no name that anybody could guess.
		await type("Workshop", "#title");
		await type("mira", "#username");
		await type("first-one", "#password");
		await click("Save and fill in");
		await expect.poll(typed).toEqual(["mira", "first-one"]);
		await expect.poll(text).toBe("");

		await open();
		await expect.poll(text).toContain("Workshop");
		await click("Edit");
		await type("second-one", "#password");
		await click("Cancel");
		await expect.poll(text).toContain("Discard your changes?");
		await click("Keep editing");
		await click("Back");
		await click("Keep editing");
		await click("Save");
		await click("Fill in");
		await expect.poll(typed).toEqual(["mira", "second-one"]);
		await expect.poll(text).toBe("");

		await open();
		await click("Edit");
		await click("Delete");
		await expect.poll(text).toContain("Nothing for this page");
		await click("Undo");
		await click("Fill in");
		await expect.poll(text).toBe("");
	});
});

test("what somebody writes stays when a click beside the window closes it", async () => {
	await withWindow(async ({ page, helper, text, click, type }) => {
		const { port } = new URL(website.url);
		const open = async () => {
			await page.bringToFront();
			await helper.evaluate(() => chrome.action.openPopup());
		};
		const written = () =>
			helper.evaluate(() => {
				const [view] = chrome.extension.getViews({ type: "popup" });
				return ["#title", "#username", "#password"].map(
					(field) =>
						view?.document.querySelector<HTMLInputElement>(field)?.value,
				);
			});
		await page.goto(`http://library.localhost:${port}/login`);
		await open();
		await click("Create login");
		await type("Library", "#title");
		await type("mira", "#username");
		await type("half", "#password");
		// The window is gone in the same moment as the last letter is there.
		await helper.evaluate(() => {
			const [view] = chrome.extension.getViews({ type: "popup" });
			const field = view?.document.querySelector("#password");
			if (!view || !field) throw new Error("nothing to type into");
			Object.getOwnPropertyDescriptor(
				Object.getPrototypeOf(field),
				"value",
			)?.set?.call(field, "half-writ");
			field.dispatchEvent(new Event("input", { bubbles: true }));
			view.close();
		});
		await expect.poll(text).toBe("");
		const kept = await helper.evaluate(async () =>
			JSON.stringify([
				await chrome.storage.local.get(),
				await chrome.storage.session.get(),
				{ ...localStorage },
				{ ...sessionStorage },
			]),
		);
		expect(kept).not.toContain("half-writ");
		expect(kept).not.toContain("Library");

		await open();
		await expect.poll(written).toEqual(["Library", "mira", "half-writ"]);
		await click("Cancel");
		await click("Discard");
		await helper.evaluate(() =>
			chrome.extension.getViews({ type: "popup" })[0]?.close(),
		);
		await expect.poll(text).toBe("");
		await open();
		await click("Create login");
		await type("Library", "#title");
		await type("mira", "#username");
		await type("whole-one", "#password");
		await helper.evaluate(() =>
			chrome.extension.getViews({ type: "popup" })[0]?.close(),
		);
		await expect.poll(text).toBe("");
		await open();
		// It still belongs to the page below the window.
		await click("Save and fill in");
		await expect(page.locator("[name=password], [type=password]")).toHaveValue(
			"whole-one",
		);
		await expect.poll(text).toBe("");
		await open();
		await expect.poll(text).toContain("Library");
		await expect.poll(text).not.toContain("New login");
		await click("Edit");
		await click("Delete");
		await expect.poll(text).not.toContain("Save");
		await helper.evaluate(() =>
			chrome.extension.getViews({ type: "popup" })[0]?.close(),
		);
	});
});

test("a card and an address go into a checkout", async () => {
	await withWindow(async ({ page, helper, visit, text, click }) => {
		await expectItems(helper);
		await helper.evaluate(
			async (accountId) => {
				const { client } = window;
				const items = client.items(accountId).getSnapshot();
				if (items.state !== "ready") throw new Error("nothing is here");
				const vaultId = items.value.vaults[0]?.vaultId ?? "";
				const drafts: Parameters<typeof client.createItem>[0]["draft"][] = [
					{
						category: "credit-card",
						data: {
							title: "Family card",
							cardNumber: "4242424242424242",
							expiryDate: "08/29",
							customFields: [],
							tags: [],
						},
					},
					{
						category: "identity",
						data: {
							title: "Mira at home",
							firstName: "Mira",
							lastName: "Sommer",
							addresses: [
								{
									id: "1",
									street: "Amselgrund 12",
									city: "Leinestadt",
									state: "",
									zip: "37073",
									country: "Germany",
								},
							],
							phoneNumbers: [],
							customFields: [],
							tags: [],
						},
					},
				];
				for (const draft of drafts)
					await client.createItem({ accountId, vaultId, draft });
			},
			await accountId(helper),
		);
		const open = async (path: string) => {
			await visit(path);
			await page.bringToFront();
			await helper.evaluate(() => chrome.action.openPopup());
		};
		const typed = () =>
			page
				.locator("input, select")
				.evaluateAll((fields) =>
					fields.map((field) => (field as HTMLInputElement).value),
				);
		await open("checkout");
		await click("Mira at home");
		await click("Fill in");
		const address = ["Mira Sommer", "Amselgrund 12", "37073"];
		await expect.poll(typed).toEqual([...address, "", "", ""]);
		await expect.poll(text).toBe("");

		await page.bringToFront();
		await helper.evaluate(() => chrome.action.openPopup());
		await click("Family card");
		await click("Fill in");
		const card = ["4242424242424242", "08", "2029"];
		await expect.poll(typed).toEqual([...address, ...card]);
		await expect.poll(text).toBe("");

		// Only what somebody can see, and only where they were.
		await visit("greedy");
		// They only prove something if they are really hidden.
		expect(
			await page.evaluate(() => {
				const styleOf = (name: string) => {
					const field = document.querySelector(`[name=${name}]`);
					return getComputedStyle(field ?? document.body);
				};
				return [styleOf("filtered").filter, styleOf("clipped").clipPath];
			}),
		).toEqual(["opacity(0.05)", "inset(100%)"]);
		await page.click("[name=shown-zip]");
		await page.bringToFront();
		await helper.evaluate(() => chrome.action.openPopup());
		await click("Mira at home");
		const named =
			"Goes into the page: Name, Street and number, Postcode, Country";
		await expect.poll(text).toContain(named);
		await click("Fill in");
		await expect.poll(text).toBe("");
		const filled = () =>
			page
				.locator("input")
				.evaluateAll((inputs) =>
					inputs.flatMap((input) =>
						(input as HTMLInputElement).value
							? [(input as HTMLInputElement).name]
							: [],
					),
				);
		// The country has a field in the colour of the page, so its name is what somebody can see.
		const given = ["shown-name", "shown-street", "shown-zip", "painted"];
		await expect.poll(filled).toEqual(given);

		// The same in the list, also when the page wants more meanwhile.
		await visit("greedy");
		await page.click("[name=shown-zip]");
		const row = () =>
			page
				.frames()
				.find((it) => it.url().endsWith("/list.html"))
				?.getByRole("menuitem");
		await expect.poll(() => row()?.textContent()).toContain(named);
		await page.evaluate(() => {
			const more = document.createElement("input");
			more.name = "later";
			more.autocomplete = "address-level2";
			document.querySelector("form")?.append(more);
		});
		await row()?.hover();
		await page.waitForTimeout(800);
		await row()?.click();
		await expect.poll(filled).toEqual(given);
	});
});

test("somebody makes a password and copies it", async () => {
	await withWindow(async ({ page, helper, visit, text, click }) => {
		const made = () =>
			helper.evaluate(
				() =>
					chrome.extension
						.getViews({ type: "popup" })[0]
						?.document.querySelector("[data-testid=made-password]")
						?.textContent ?? "",
			);
		await visit();
		await page.bringToFront();
		await helper.evaluate(() => chrome.action.openPopup());
		await click("Make a password");
		await expect.poll(made).toHaveLength(16);
		const first = await made();
		await click("Make another one");
		await expect.poll(made).not.toBe(first);
		const second = await made();
		await click("Copy");
		await expect
			.poll(() => page.evaluate(() => navigator.clipboard.readText()))
			.toBe(second);
		await helper.evaluate(() =>
			chrome.extension.getViews({ type: "popup" })[0]?.close(),
		);
		await expect.poll(text).toBe("");
	});
});

test("one browser holds two Accounts, and the settings belong to the open one", async () => {
	await withWindow(async ({ page, helper, visit, text, click }) => {
		const open = async () => {
			await page.bringToFront();
			await helper.evaluate(() => chrome.action.openPopup());
		};
		const close = async () => {
			await helper.evaluate(() =>
				chrome.extension.getViews({ type: "popup" })[0]?.close(),
			);
			await expect.poll(text).toBe("");
		};
		const first = await accountId(helper);
		await helper.evaluate(
			async ({ account, accountId }) => {
				const { client } = window;
				const { team } = await client.readTeamPage({ accountId });
				const invitation = await client.createTeamInvitation({
					accountId,
					teamId: team?.id ?? "",
					email: account.email,
					role: "member",
					vaults: [],
				});
				if (invitation.type !== "teamInvitationCreated")
					throw new Error("Nobody was invited.");
				await client.prepareSignup();
				// The token stands at the end of the link, behind the secret part of the address.
				const invitationToken = invitation.link.split("/").at(-1) ?? null;
				await client.completeSignup({ ...account, invitationToken });
			},
			{ account: OTHER_ACCOUNT, accountId: first },
		);
		await visit("login");

		await open();
		await click("Karla Winter, account and settings");
		// The menu names whoever is not here, with the way to them.
		await click("Mira Sommer", "[role=menuitem]");
		await expect.poll(text).toContain("Leine Bank");
		await click("Mira Sommer, account and settings");
		await click("Settings", "[role=menuitem]");
		await click("never", "[role=radio]");
		await expect.poll(text).toContain("Your browser can still lock Bittery");
		expect(
			await helper.evaluate((id) => window.client.inactivityTimeout(id), first),
		).toBe(-1);
		await click("Back");

		// One button locks both.
		await click("Lock");
		await expect
			.poll(() =>
				helper.evaluate(() =>
					window.client
						.session()
						.getSnapshot()
						.accounts.map(({ access }) => access),
				),
			)
			.toEqual(["locked", "locked"]);
		await click("Mira Sommer, account and settings");
		await click("Karla Winter", "[role=menuitem]");
		await expect.poll(text).toContain("Hello, Karla");
		await close();
		await helper.evaluate((id) => {
			window.client.selectAccount(id);
			return window.client.setInactivityTimeout(id, 600_000);
		}, first);
		await unlock(helper);
	});
});

test("the marked search result stays in sight and says whose login it is", async () => {
	const page = await openWindow();
	await page.setViewportSize({ width: 388, height: 320 });
	await expectItems(page);
	await page.evaluate(
		async (accountId) => {
			const client = window.client;
			const items = client.items(accountId).getSnapshot();
			if (items.state !== "ready") throw new Error("nothing is here");
			await client.importItems({
				accountId,
				vaultId: items.value.vaults[0]?.vaultId ?? "",
				items: Array.from({ length: 8 }, (_, at) => ({
					draft: {
						category: "login",
						data: { title: `Bakery ${at}`, username: `baker${at}` },
					},
					favorite: false,
				})),
			});
		},
		await accountId(page),
	);
	const search = page.getByRole("combobox", { name: "What do you need?" });
	await search.fill("Bakery");
	await expect(page.getByText("Bakery 7")).toBeVisible();
	const marked = page.getByRole("option", { selected: true });
	for (const [key, index] of [
		["ArrowDown", 7],
		["ArrowUp", 0],
	] as const) {
		for (let n = 0; n < 7; n++) await search.press(key);
		await expect(search).toBeFocused();
		await expect(marked).toHaveAccessibleName(
			`Bakery ${index}, baker${index}, Personal`,
		);
		await expect(search).toHaveAttribute(
			"aria-activedescendant",
			(await marked.getAttribute("id")) ?? "",
		);
		await expect
			.poll(() =>
				marked.evaluate((row) => {
					const box = (row.closest("li") ?? row).getBoundingClientRect();
					const header = document.querySelector("header");
					const footer = document.querySelector("footer");
					return (
						box.top >= (header?.getBoundingClientRect().bottom ?? 0) &&
						box.bottom <= (footer?.getBoundingClientRect().top ?? innerHeight)
					);
				}),
			)
			.toBe(true);
	}
	await page.close();
});

test("somebody finds a vault by name when saving a login", async () => {
	await withWindow(async ({ page, helper }) => {
		await expectItems(helper);
		const name = "Tübingen office, purchasing and deliveries";
		const target = { accountId: await accountId(helper), name };
		await helper.evaluate(async ({ accountId, name }) => {
			for (let at = 0; at < 9; at++)
				await window.client.createVault({
					accountId,
					name: at === 8 ? name : `Office ${at}`,
					icon: "folder",
					vaultType: "personal",
					shortForm: null,
				});
		}, target);
		// Once the last vault has its member, the list of places is ready.
		await expect
			.poll(() =>
				helper.evaluate(({ accountId, name }) => {
					const items = window.client.items(accountId).getSnapshot();
					return (
						items.state === "ready" &&
						items.value.vaults.some(
							(vault) => vault.name === name && vault.members.length > 0,
						)
					);
				}, target),
			)
			.toBe(true);
		const { card, signIn, words, answer } = signingIn(page, helper);
		await signIn("fresh bread", "bakery");
		await expect.poll(words).toContain("Save login?");
		expect(await words()).not.toContain(name);
		const frame = card();
		if (!frame) throw new Error("No card");
		await frame.getByRole("button", { name: /only for you/ }).click();
		const find = frame.getByPlaceholder("Find a vault");
		await find.fill("Tübingen");
		await expect(frame.getByRole("option")).toHaveCount(1);
		await find.press("Enter");
		const chosen = frame.getByRole("button", { name: new RegExp(name) });
		await expect(chosen).toBeVisible();
		expect(
			await chosen.evaluate((button) =>
				[...button.querySelectorAll("span")].every(
					(part) => part.scrollWidth <= part.clientWidth,
				),
			),
		).toBe(true);
		await answer("Save");
		await expect.poll(words).toContain(`Saved in ${name}`);
		expect(
			await frame
				.getByText(`Saved in ${name}`)
				.evaluate((line) => line.scrollWidth <= line.clientWidth),
		).toBe(true);
	});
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

test("a click on a page with hundreds of fields goes on at once", async () => {
	const page = await browser.newPage();
	const { port } = new URL(website.url);
	await page.goto(`http://fields.localhost:${port}/fields`);
	await page.waitForTimeout(500);
	const times: number[] = [];
	for (const [field, count] of [
		["button", 6],
		["p", 6],
		["[name=f250]", 1],
		["[name=f251]", 1],
		["[name=f252]", 1],
	] as const)
		for (let n = 0; n < count; n++) {
			await page.click(field);
			times.push(
				await page.evaluate(
					() => (window as unknown as { clicked: number }).clicked,
				),
			);
		}
	const longest = Math.max(...times);
	console.log(`clicks: ${times.map((it) => it.toFixed(1)).join(" ")} ms`);
	// Nobody notices this much, also when the computer has a lot to do.
	expect(longest).toBeLessThan(30);
	await page.close();
});

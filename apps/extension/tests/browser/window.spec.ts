/** Signing in, passkeys and the small window. */

import { wholeAddress } from "@bittery/shared/server-address";
import { type CDPSession, expect, type Page, test } from "@playwright/test";
import { E2E_DOOR_KEY } from "../../../web/tests/fixtures/door";
import {
	accountId,
	addLogin,
	browser,
	expectItems,
	openWindow,
	PASSWORD,
	SERVER,
	SERVER_URL,
	session,
	signUp,
	typeInto,
	unlock,
	useExtension,
	website,
	withWindow,
} from "./extension";

useExtension({ isSignedIn: false });

const OTHER_ACCOUNT = {
	serverUrl: SERVER_URL,
	email: "karla@example.com",
	name: "Karla Winter",
	vaultName: "Private",
	masterPassword: "another good password",
	insecureTransportConfirmed: true,
};

/** The browser gives every start of the service worker another id. */
const serviceWorkers = (page: Page) =>
	page.evaluate(async () => {
		const { BACKGROUND } = chrome.runtime.ContextType;
		const found = await chrome.runtime.getContexts({
			contextTypes: [BACKGROUND],
		});
		return found.map(({ contextId }) => contextId);
	});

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
	const secretKey = await signUp(page);

	await page.evaluate((id) => window.client.signOut(id), await accountId(page));
	await expect.poll(() => session(page)).toBe("signedOut");
	await page.evaluate((input) => window.client.signIn(input), {
		serverUrl: SERVER_URL,
		email: "mira@example.com",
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

test("a copied password leaves the clipboard after the window has closed", async () => {
	await withWindow(async ({ page, helper, visit, text, click, type }) => {
		await browser.grantPermissions(["clipboard-read"], {
			origin: new URL(website.url).origin,
		});
		await addLogin(helper, {
			title: "Leine Bank",
			url: "https://leine-bank.example",
			username: "4471 0082",
		});
		const copied = () => page.evaluate(() => navigator.clipboard.readText());
		await visit();
		await page.bringToFront();
		await helper.evaluate(() => chrome.action.openPopup());
		// It is not for this page, so nobody sees it before they look for it.
		await expect.poll(text).toContain("localhost");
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
		const kept = await helper.evaluate(() =>
			JSON.stringify([{ ...localStorage }, { ...sessionStorage }]),
		);
		expect(kept).not.toContain("half-writ");
		expect(kept).not.toContain("Library");
		// It has no permission for another place.
		expect(await helper.evaluate(() => "storage" in chrome)).toBe(false);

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
		await expect(page.locator("[name=password]")).toHaveValue("whole-one");
		await expect.poll(text).toBe("");
		await open();
		await click("Edit");
		await expect.poll(written).toEqual(["Library", "mira", "whole-one"]);
		await click("Delete");
		await expect.poll(text).not.toContain("Save");
		await helper.evaluate(() =>
			chrome.extension.getViews({ type: "popup" })[0]?.close(),
		);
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

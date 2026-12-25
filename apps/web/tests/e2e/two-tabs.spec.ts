import type { BrowserContext, Page } from "@playwright/test";
import {
	expect,
	generateTestUser,
	signIn,
	signUp,
	type TestUser,
	test,
} from "../fixtures/auth";
import { runE2eSql, sqlString } from "../fixtures/e2e-database";
import { uiText } from "../fixtures/messages";
import { createSyncTransportProxy } from "../fixtures/sync-transport-proxy";
import {
	createItem,
	createVault,
	expectAllSent,
	gotoRoute,
	itemRow,
	openNewItem,
	openSetting,
	openVault,
	settingsPage,
	unlock,
	VAULT_READY_TIMEOUT_MS,
	vaultNavLink,
} from "../fixtures/vault";

/** Tabs of one browser share the local data, and each has its own keys and Session. */

const TEST_BUDGET_MS = 180000;
const MINUTE_MS = 60_000;
const LOCKS_AFTER_MS = 5 * MINUTE_MS;

let user: TestUser;
let vaultId: string;

test.beforeAll(async ({ browser }) => {
	test.setTimeout(TEST_BUDGET_MS);
	const context = await browser.newContext();
	try {
		const page = await context.newPage();
		user = await signUp(page, generateTestUser());
		vaultId = await createVault(page, "Shared by tabs");
	} finally {
		await context.close();
	}
});

/** Another tab of the browser that `context` stands for, unlocked and on the Vault. */
async function openTab(context: BrowserContext): Promise<Page> {
	const tab = await context.newPage();
	await tab.goto("/vaults");
	await unlock(tab, user.password);
	await openVault(tab, vaultId);
	return tab;
}

async function signedInTab(context: BrowserContext): Promise<Page> {
	const tab = await context.newPage();
	await signIn(tab, user);
	await openVault(tab, vaultId);
	return tab;
}

function createLogin(page: Page, title: string): Promise<string> {
	return createItem(page, "login", async (sheet) => {
		await sheet.locator("#title").fill(title);
		await sheet.locator("#username").fill("somebody");
	});
}

/** Moves the clock of a tab, for the page and for Core in its Worker. */
async function advanceClock(tabs: Page[], milliseconds: number): Promise<void> {
	const advance = (by: number) => {
		const now = Date.now.bind(Date);
		Date.now = () => now() + by;
	};
	for (const tab of tabs) {
		await tab.evaluate(advance, milliseconds);
		for (const worker of tab.workers())
			await worker.evaluate(advance, milliseconds);
	}
}

async function setHidden(tab: Page, hidden: boolean): Promise<void> {
	await tab.evaluate((hidden) => {
		Object.defineProperty(document, "visibilityState", {
			configurable: true,
			get: () => (hidden ? "hidden" : "visible"),
		});
		document.dispatchEvent(new Event("visibilitychange"));
	}, hidden);
}

/** Calls the Runtime of a page the way the app does. */
function runtime<T>(tab: Page, method: string, ...args: unknown[]): Promise<T> {
	return tab.evaluate(
		async ({ method, args }) => {
			const path = "/src/lib/runtime.ts";
			const { runtimeClient } = await import(/* @vite-ignore */ path);
			return runtimeClient[method](...args);
		},
		{ method, args },
	);
}

const accountId = (tab: Page) => runtime<string>(tab, "resolveAccount");

/** Needs a Session that the Server still accepts. */
const deviceList = async (tab: Page) =>
	runtime<{ id: string; isCurrentSession: boolean }[]>(
		tab,
		"readDeviceSessions",
		{ accountId: await accountId(tab) },
	);

async function currentSession(tab: Page): Promise<string> {
	const devices = await deviceList(tab);
	const current = devices.find((device) => device.isCurrentSession);
	if (!current) throw new Error("The Server does not know this Session.");
	return current.id;
}

/** Everything of an Account in the database of this browser but the Account itself. */
const storedRows = (tab: Page) =>
	tab.evaluate(async () => {
		const settled = <T>(request: IDBRequest<T>) =>
			new Promise<T>((resolve, reject) => {
				request.onsuccess = () => resolve(request.result);
				request.onerror = () => reject(request.error);
			});
		const database = await settled(indexedDB.open("bittery_replica"));
		try {
			const rows = database.transaction("rows").objectStore("rows");
			return await settled(rows.count());
		} finally {
			database.close();
		}
	});

/** One tab at a time talks to the Server. A turn that nobody ends would slow down every tab. */
const nobodyHasTheTurn = (tab: Page) =>
	expect
		.poll(() =>
			tab.evaluate(async () => {
				const { held = [] } = await navigator.locks.query();
				return held.filter((lock) =>
					lock.name?.startsWith("bittery:runtime-server:"),
				).length;
			}),
		)
		.toBe(0);

/** The Items that the tabs of this browser send from now on. */
function sentItems(context: BrowserContext): Set<string> {
	const sent = new Set<string>();
	context.on("request", (request) => {
		const [, itemId] =
			new URL(request.url()).pathname.match(/\/items\/([^/]+)$/) ?? [];
		if (request.method() === "PUT" && itemId !== undefined) sent.add(itemId);
	});
	return sent;
}

const notice = (tab: Page) => tab.getByTestId("session-ended-notice");

async function lockInMenu(tab: Page): Promise<void> {
	await tab.getByTestId("user-menu").click();
	await tab.getByTestId("lock-button").click();
}

const onLockScreen = (tab: Page) =>
	expect(tab.locator("#password")).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});

test("two tabs edit side by side, count as one device and lock together", async ({
	context,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const sent = sentItems(context);
	const first = await signedInTab(context);
	const second = await openTab(context);

	const [fromFirst, fromSecond] = await Promise.all([
		createLogin(first, "From the first tab"),
		createLogin(second, "From the second tab"),
	]);
	for (const tab of [first, second]) {
		await expect(itemRow(tab, "From the first tab")).toBeVisible();
		await expect(itemRow(tab, "From the second tab")).toBeVisible();
		await expect(notice(tab)).toBeHidden();
	}
	await expect
		.poll(() => [...sent].sort())
		.toEqual([fromFirst, fromSecond].sort());
	// A tab that waits for an answer for more than five seconds loses its turn, and then the other one
	// sends the same once more. The Server decides about it once.
	await Promise.all([expectAllSent(first), expectAllSent(second)]);
	const versions = `SELECT version FROM item WHERE id IN ('${fromFirst}', '${fromSecond}')`;
	expect(runE2eSql(`COPY (${versions}) TO STDOUT`)).toBe("1\n1");

	// A new Vault makes every tab load everything again.
	const created = await createVault(first, "Created in the first tab");
	await expect(vaultNavLink(second, created)).toBeVisible();
	await createLogin(second, "After the new Vault");
	await openVault(first, vaultId);
	await expect(itemRow(first, "After the new Vault")).toBeVisible();

	const devices = await deviceList(second);
	expect(devices.filter((device) => device.isCurrentSession)).toHaveLength(1);
	// One is the browser that signed up, the other is this one with its two tabs.
	expect(devices).toHaveLength(2);

	const vaultPage = second.url();
	await lockInMenu(first);
	await Promise.all([onLockScreen(first), onLockScreen(second)]);
	await unlock(second, user.password);
	await second.waitForURL(vaultPage);
	await expect(itemRow(second, "From the first tab")).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await onLockScreen(first);
	await nobodyHasTheTurn(second);
});

test("what somebody was writing stands there again after a lock, and nowhere else", async ({
	context,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const first = await signedInTab(context);
	const second = await openTab(context);
	const form = await openNewItem(second, "secure-note");
	await form.locator("#title").fill("A thought");
	await form.locator("#note").fill("not yet finished");
	// Core gets it once somebody has paused.
	await second.waitForTimeout(1_500);

	await lockInMenu(first);
	await Promise.all([onLockScreen(first), onLockScreen(second)]);
	await expect(form).toHaveCount(0);
	await unlock(second, user.password);
	await expect(form).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect(form.locator("#title")).toHaveValue("A thought");
	await expect(form.locator("#note")).toHaveValue("not yet finished");
	await form.getByTestId("item-form-submit-button").click();
	await expect(itemRow(second, "A thought")).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});

	// It is saved, so nothing waits any more.
	await lockInMenu(second);
	await onLockScreen(second);
	await unlock(second, user.password);
	await expect(itemRow(second, "A thought")).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(form).toHaveCount(0);
});

test("a duplicated tab gets a Session of its own", async ({ context }) => {
	test.setTimeout(TEST_BUDGET_MS);
	const original = await signedInTab(context);
	const [copy] = await Promise.all([
		context.waitForEvent("page"),
		original.evaluate(() => void window.open("/vaults")),
	]);
	await unlock(copy, user.password);
	await openVault(copy, vaultId);

	await deviceList(original);
	await deviceList(copy);
	await expect(notice(original)).toBeHidden();
	await expect(notice(copy)).toBeHidden();
});

test("a Session that is over keeps the page, and its changes are sent after the password", async ({
	context,
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const page = await signedInTab(context);
	const otherContext = await browser.newContext();
	try {
		const other = await signedInTab(otherContext);
		const session = await currentSession(page);
		runE2eSql(`DELETE FROM session WHERE id = '${sqlString(session)}'`);

		await expect(notice(page)).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		await createLogin(page, "Written without a Session");
		await expect(itemRow(other, "Written without a Session")).toHaveCount(0);
		// The notice is enough, so what the Server refuses adds no message of its own.
		await expect(
			page.locator('[data-sonner-toast][data-type="error"]'),
		).toHaveCount(0);

		const url = page.url();
		await notice(page).getByRole("button").press("Enter");
		const dialog = page.getByTestId("session-ended-dialog");
		const password = dialog.locator("#session-ended-password");
		await expect(password).toBeFocused();
		await password.fill(`${user.password} wrong`);
		await password.press("Enter");
		await expect(dialog.getByRole("alert")).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await password.fill(user.password);
		await password.press("Enter");

		await expect(notice(page)).toBeHidden({ timeout: VAULT_READY_TIMEOUT_MS });
		await expect(dialog).toBeHidden();
		expect(page.url()).toBe(url);
		await expect(itemRow(page, "Written without a Session")).toBeVisible();
		await expect(itemRow(other, "Written without a Session")).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
	} finally {
		await otherContext.close();
	}
});

test("a device that was signed out while it was locked and offline keeps nothing", async ({
	context,
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const lost = await signedInTab(context);
	await createLogin(lost, "On the lost device");
	await expectAllSent(lost);
	const session = await currentSession(lost);
	await lockInMenu(lost);
	await onLockScreen(lost);
	await context.setOffline(true);
	const otherContext = await browser.newContext();
	try {
		const other = await signedInTab(otherContext);
		await expect(itemRow(other, "On the lost device")).toBeVisible();
		await runtime(other, "revokeDeviceSession", {
			accountId: await accountId(other),
			sessionId: session,
		});
		expect(await storedRows(lost)).toBeGreaterThan(0);

		await context.setOffline(false);
		await expect
			.poll(() => storedRows(lost), { timeout: VAULT_READY_TIMEOUT_MS })
			.toBe(0);
		// The master password alone opens nothing here any more.
		await expect(lost.getByTestId("signin-form")).toBeVisible();
		await expect(
			lost.getByRole("heading", { name: uiText("signed_out_title") }),
		).toBeVisible();
		await expect(itemRow(other, "On the lost device")).toBeVisible();
	} finally {
		await otherContext.close();
	}
});

test("activity in one tab keeps both open, and without any both lock", async ({
	context,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const first = await signedInTab(context);
	await gotoRoute(first, "/settings", settingsPage(first));
	await first
		.getByRole("radio", {
			name: uiText("lock_minutes", { count: 5 }),
			exact: true,
		})
		.click();
	await expect
		.poll(async () =>
			runtime(first, "inactivityTimeout", await accountId(first)),
		)
		.toBe(LOCKS_AFTER_MS);
	const second = await openTab(context);

	for (let round = 0; round < 3; round += 1) {
		await advanceClock([first, second], 0.7 * LOCKS_AFTER_MS);
		await second.mouse.move(200 + round * 10, 200);
		await runtime(first, "recheckDevice");
	}
	await expect(first.getByTestId("user-menu")).toBeVisible();
	await expect(second.getByTestId("user-menu")).toBeVisible();

	await advanceClock([first, second], 1.1 * LOCKS_AFTER_MS);
	await Promise.all([onLockScreen(first), onLockScreen(second)]);
});

test("a tab that slept past the time shows nothing when it comes back", async ({
	context,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const page = await signedInTab(context);
	await setHidden(page, true);
	await expect(page.locator("body")).toHaveCSS("opacity", "0");
	// What every frame shows from the return until the lock screen is there.
	await page.evaluate(() => {
		const shown: string[] = [];
		Object.assign(window, { shown });
		const look = () => {
			const app = document.querySelector('[data-testid="user-menu"]');
			if (app !== null && getComputedStyle(document.body).opacity !== "0")
				shown.push(document.body.textContent);
			requestAnimationFrame(look);
		};
		look();
	});
	await advanceClock([page], 11 * MINUTE_MS);
	await setHidden(page, false);
	await onLockScreen(page);
	await expect(page.locator("body")).toHaveCSS("opacity", "1");
	expect(
		await page.evaluate(() => (window as unknown as { shown: string[] }).shown),
	).toEqual([]);
});

test("a new master password opens the other tab and the other browser again", async ({
	context,
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const sent = sentItems(context);
	const first = await signedInTab(context);
	const second = await openTab(context);
	const otherContext = await browser.newContext();
	try {
		const other = await signedInTab(otherContext);
		await gotoRoute(first, "/settings", settingsPage(first));
		const change = await openSetting(first, "password");
		const newPassword = `${user.password}-new`;
		await change.locator("#password-current").fill(user.password);
		await change.locator("#password-next").fill(newPassword);
		await change.locator("#password-again").fill(newPassword);
		await change
			.getByRole("button", { name: uiText("password_change") })
			.click();

		// This tab holds the keys of the old password, so it locks like after any other lock.
		const vaultPage = second.url();
		await onLockScreen(second);
		user = { ...user, password: newPassword };
		await unlock(second, newPassword);
		await second.waitForURL(vaultPage);
		const created = await createLogin(second, "After the new password");

		// The new sheet is there. Whoever does not want it now closes its card.
		await expect(first.getByTestId("new-kit")).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await first.keyboard.press("Escape");
		await expect(notice(first)).toBeHidden();
		await openVault(first, vaultId);
		await expect(itemRow(first, "After the new password")).toBeVisible();
		await nobodyHasTheTurn(first);
		expect([...sent]).toEqual([created]);

		await expect(notice(other)).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await notice(other).getByRole("button").click();
		const password = other.locator("#session-ended-password");
		await password.fill(newPassword);
		await password.press("Enter");
		await expect(notice(other)).toBeHidden({ timeout: VAULT_READY_TIMEOUT_MS });
		await expect(itemRow(other, "After the new password")).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
	} finally {
		await otherContext.close();
	}
});

test("a tab that slept through a log out starts again without the Account", async ({
	context,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const first = await signedInTab(context);
	const second = await openTab(context);
	const browser = await first.evaluate(() =>
		localStorage.getItem("bittery_browser_id"),
	);
	const sessions = () =>
		runE2eSql(
			`COPY (SELECT count(*) FROM session WHERE client_id = '${sqlString(browser ?? "")}') TO STDOUT`,
		);
	expect(sessions()).toBe("2");
	await first.getByTestId("user-menu").click();
	await first.getByTestId("sign-out-button").click();
	await first.getByTestId("log-out-confirm").click();
	for (const tab of [first, second])
		await expect(tab.getByTestId("signin-form")).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
	expect(
		await second.evaluate(() =>
			[...Object.keys(localStorage), ...Object.keys(sessionStorage)].filter(
				(key) => key.includes(":account:"),
			),
		),
	).toEqual([]);
	await expect.poll(sessions).toBe("0");
});

test("a log out ends the Session of every tab, also when the Server is slow", async ({
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const connection = await createSyncTransportProxy();
	const context = await browser.newContext({
		proxy: { server: connection.url },
	});
	try {
		const first = await signedInTab(context);
		const second = await openTab(context);
		const browserId = await first.evaluate(() =>
			localStorage.getItem("bittery_browser_id"),
		);
		const sessions = () =>
			runE2eSql(
				`COPY (SELECT count(*) FROM session WHERE client_id = '${sqlString(browserId ?? "")}') TO STDOUT`,
			);
		expect(sessions()).toBe("2");

		// The other tab hears of it and loads again long before this has passed.
		connection.setDelay(1_500);
		await first.getByTestId("user-menu").click();
		await first.getByTestId("sign-out-button").click();
		await first.getByTestId("log-out-confirm").click();
		for (const tab of [first, second])
			await expect(tab.getByTestId("signin-form")).toBeVisible({
				timeout: VAULT_READY_TIMEOUT_MS,
			});
		await expect.poll(sessions).toBe("0");
	} finally {
		await context.close();
		await connection.close();
	}
});

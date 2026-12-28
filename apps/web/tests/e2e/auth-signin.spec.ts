import type { Page } from "@playwright/test";
import {
	enterCredentials,
	expect,
	generateTestUser,
	signIn,
	signOut,
	signUp,
	type TestUser,
	test,
	waitForAppReady,
} from "../fixtures/auth";
import { runE2eSql, sqlString } from "../fixtures/e2e-database";
import { uiText } from "../fixtures/messages";
import { ApiErrors } from "../fixtures/network-helpers";
import {
	createItem,
	expectAllSent,
	itemRow,
	reloadRoute,
	unlock,
} from "../fixtures/vault";

/**
 * Sign-in, quick unlock, sign-out and the states the login screen shows in
 * between.
 *
 * One signup for the whole file, on a throwaway context: Argon2id
 * plus SRP is too expensive to repeat per
 * test, and nothing here needs a second account.
 */

/** Vite's first paint of an auth route on a cold dev server. */
const COLD_START_MS = 60000;

/** One SRP handshake, which re-derives the master key from the password. */
const SIGN_IN_MS = 120000;

const RUNTIME_STORAGE_PREFIX = "bittery:runtime:platform-storage:";
/** The part of a Secret Key the server keeps, so it can be shown as a hint. */
function secretKeyHint(secretKey: string): string {
	return secretKey.split("-").slice(0, 2).join("-");
}

/** Every value the app keeps in this browser profile, by the store that holds it. */
async function browserStorage(page: Page) {
	return page.evaluate(() => {
		const copy = (store: Storage): Record<string, string> =>
			Object.fromEntries(Object.entries(store));
		return { local: copy(localStorage), session: copy(sessionStorage) };
	});
}

let user: TestUser;
let signedUpStorage: Awaited<ReturnType<typeof browserStorage>>;

test.beforeAll(async ({ browser }) => {
	test.setTimeout(300000);
	const context = await browser.newContext();
	try {
		const page = await context.newPage();
		user = await signUp(page, generateTestUser());
		signedUpStorage = await browserStorage(page);
	} finally {
		await context.close();
	}
});

test("each stored value lives in the store that owns it, and all of them belong to Core", () => {
	const { local, session } = signedUpStorage;
	const runtimeAccountId = local.bittery_runtime_account_id ?? "";
	expect(runtimeAccountId).not.toBe("");
	expect(
		Object.keys(local).filter((key) => !key.startsWith(RUNTIME_STORAGE_PREFIX)),
	).toEqual(
		expect.arrayContaining([
			"bittery_browser_id",
			"bittery_runtime_account_id",
		]),
	);
	expect(
		Object.keys(local).filter(
			(key) =>
				key.startsWith("bittery_") &&
				!["bittery_browser_id", "bittery_runtime_account_id"].includes(key),
		),
	).toEqual([]);

	const runtimeAccountPrefix = `${RUNTIME_STORAGE_PREFIX}account:${new TextEncoder().encode(runtimeAccountId).byteLength}:${runtimeAccountId}:incarnation:`;
	const runtimeKeys = (store: Record<string, string>) =>
		Object.keys(store).filter((key) => key.startsWith(RUNTIME_STORAGE_PREFIX));
	const runtimeLocalKeys = runtimeKeys(local);
	expect(runtimeLocalKeys).toContain(`${RUNTIME_STORAGE_PREFIX}device-catalog`);
	// Auto-lock needs the time of the last input in any tab.
	expect(runtimeLocalKeys).toContain(`${RUNTIME_STORAGE_PREFIX}last-activity`);
	// Biometrics and the Session count with the latest time that was seen here.
	expect(runtimeLocalKeys).toContain(`${RUNTIME_STORAGE_PREFIX}latest-time`);
	expect(runtimeLocalKeys).toHaveLength(5);
	expect(
		runtimeLocalKeys
			.filter((key) => key.startsWith(runtimeAccountPrefix))
			.map((key) => key.split(":").at(-1))
			.sort(),
	).toEqual(["metadata", "quick-unlock"]);
	const runtimeSessionKeys = runtimeKeys(session);
	expect(runtimeSessionKeys).toHaveLength(1);
	expect(runtimeSessionKeys[0]?.startsWith(runtimeAccountPrefix)).toBe(true);
	expect(runtimeSessionKeys[0]?.endsWith(":current-session")).toBe(true);
});

test("a fresh device asks for email, Secret Key and password, and says how the key begins", async ({
	page,
}) => {
	test.setTimeout(SIGN_IN_MS + COLD_START_MS);

	await page.goto("/login");
	const email = page.getByTestId("signin-form").locator("#email");
	await expect(email).toBeFocused({ timeout: COLD_START_MS });
	await email.fill("not an address");
	await email.press("Enter");
	await expect(page.getByRole("alert")).toHaveText(
		uiText("sign_in_email_invalid"),
	);
	await email.fill(user.email);
	await email.press("Enter");

	// The Server knows the start of the key from the address, and nothing more of it.
	const key = page.locator("#secretKey");
	await expect(key).toBeFocused();
	await expect(
		page.getByText(
			uiText("sign_in_key_begins", { hint: secretKeyHint(user.secretKey) }),
		),
	).toBeVisible();
	const next = page.getByRole("button", { name: uiText("outside_continue") });
	await expect(next).toBeDisabled();
	// Somebody types only what follows the beginning that stands there.
	await key.pressSequentially(user.secretKey.slice(3).replaceAll("-", ""));
	await expect(key).toHaveValue(user.secretKey);
	await next.click();

	// The back button of the browser leads one step back, and nothing is lost.
	await expect(page.locator("#password")).toBeFocused();
	await page.goBack();
	await expect(key).toHaveValue(user.secretKey);
	await page.goForward();
	await page.locator("#password").fill(user.password);
	await page.getByTestId("signin-submit-button").click();

	await page.waitForURL("**/vaults", { timeout: SIGN_IN_MS });
	await waitForAppReady(page);
});

test("nothing that somebody writes gets into the address, the history or the storage", async ({
	page,
}) => {
	test.setTimeout(SIGN_IN_MS + COLD_START_MS);
	const kept = () =>
		page.evaluate(() =>
			JSON.stringify([
				location.href,
				history.state,
				{ ...localStorage },
				{ ...sessionStorage },
			]),
		);

	await page.goto("/login");
	await enterCredentials(page, {
		...user,
		password: `${user.password}-wrong`,
	});
	await expect(page.getByRole("alert")).toHaveText(uiText("sign_in_wrong"), {
		timeout: SIGN_IN_MS,
	});
	expect(await kept()).not.toContain(user.secretKey);
	expect(await kept()).not.toContain(user.password);

	// A step that is left takes its secret along.
	await page.getByRole("button", { name: uiText("ui_back") }).click();
	await expect(page.locator("#secretKey")).toBeVisible();
	expect(await page.content()).not.toContain(user.password);
	await page.getByRole("button", { name: uiText("outside_continue") }).click();
	await expect(page.locator("#password")).toHaveValue("");

	// After a reload the page has forgotten everything and begins again.
	await page.reload();
	await expect(page.getByTestId("signin-form").locator("#email")).toHaveValue(
		"",
		{ timeout: COLD_START_MS },
	);
});

test("quick unlock takes the master password alone and leads into the search", async ({
	page,
}) => {
	test.setTimeout(SIGN_IN_MS * 2 + COLD_START_MS);

	// Quick unlock is offered exactly when the device still holds the Secret Key and
	// pinned KDF profile, which is what the sign-in just above leaves behind.
	await signIn(page, user);

	await page.goto("/login");
	const field = page.getByTestId("unlock-form").locator("#password");
	await expect(field).toBeFocused({ timeout: COLD_START_MS });
	await expect(page.locator("#secretKey")).toHaveCount(0);
	await field.fill(`${user.password}-wrong`);
	await field.press("Enter");
	await expect(page.getByTestId("unlock-said")).toHaveText(
		uiText("unlock_wrong"),
		{ timeout: SIGN_IN_MS },
	);
	await expect(field).toBeFocused();

	await unlock(page, user.password);
	await page.waitForURL("**/vaults", { timeout: SIGN_IN_MS });
	await waitForAppReady(page);
	await expect(page.locator("search input")).toBeFocused();
});

test("without a connection the master password opens what is here already", async ({
	page,
	context,
}) => {
	test.setTimeout(SIGN_IN_MS * 2 + COLD_START_MS);
	await signIn(page, user);
	const title = "For the train";
	await createItem(page, "secure-note", (sheet) =>
		sheet.locator("#title").fill(title),
	);
	await expectAllSent(page);
	await page.getByTestId("user-menu").click();
	await page.getByTestId("lock-button").click();
	await expect(page.getByTestId("unlock-form")).toBeVisible();
	const offline = () =>
		page.evaluate(async (module) => {
			const { runtimeClient } = await import(module);
			return runtimeClient.session().getSnapshot().offline;
		}, "/src/lib/runtime.ts");
	expect(await offline()).toBeNull();

	await context.setOffline(true);
	await unlock(page, `${user.password}-wrong`);
	await expect(page.getByTestId("unlock-said")).toHaveText(
		uiText("unlock_wrong"),
		{ timeout: SIGN_IN_MS },
	);
	await unlock(page, user.password);
	await expect(itemRow(page, title)).toBeVisible({ timeout: SIGN_IN_MS });
	// Every client can say how old this is.
	expect(Date.parse((await offline()).completeAt)).toBeGreaterThan(0);
	const line = page.getByRole("status").filter({ hasText: uiText("offline") });
	await expect(line).toContainText(uiText("offline_changes"));

	await context.setOffline(false);
	await expect.poll(offline, { timeout: SIGN_IN_MS }).toBeNull();
	await expect(line).toHaveCount(0);
});

test("whoever loses the connection can still open every page", async ({
	page,
	context,
}) => {
	test.setTimeout(SIGN_IN_MS * 2 + COLD_START_MS);
	const loadedPages: string[] = [];
	page.on("requestfinished", (request) => {
		if (request.url().includes("tsr-split"))
			loadedPages.push(new URL(request.url()).pathname);
	});
	await signIn(page, user);
	await expect(page.getByTestId("user-menu")).toBeVisible();
	// The app gets its other pages in the background.
	for (const route of ["security", "settings/index"])
		await expect
			.poll(() => loadedPages, { timeout: SIGN_IN_MS })
			.toContainEqual(expect.stringContaining(`/_app/${route}.tsx`));
	await page.evaluate(() => {
		(globalThis as unknown as { isStillHere: boolean }).isStillHere = true;
	});
	await context.setOffline(true);
	// A page that is not here yet would make the browser load everything again, and nothing would come.
	await page.locator('a[href="/security"]').first().click();
	await expect(page.getByRole("heading", { level: 1 }).first()).toBeVisible();
	await page.getByTestId("user-menu").click();
	await page
		.getByRole("menuitem", { name: uiText("settings"), exact: true })
		.click();
	await expect(page.getByTestId("setting-travel")).toBeVisible();
	expect(
		await page.evaluate(
			() => (globalThis as unknown as { isStillHere?: boolean }).isStillHere,
		),
	).toBe(true);
	await context.setOffline(false);
});

test("after too many tries the page counts the pause down and then lets somebody try again", async ({
	page,
}) => {
	test.setTimeout(SIGN_IN_MS * 2 + COLD_START_MS);
	await signIn(page, user);
	await page.goto("/login");
	const attempts = "**/api/v1/auth/login-attempts";
	await page.route(attempts, (route) =>
		route.fulfill({
			status: 429,
			contentType: "application/problem+json",
			headers: {
				"Retry-After": "4",
				"Access-Control-Allow-Origin": "*",
				"Access-Control-Expose-Headers": "Retry-After",
			},
			body: JSON.stringify({
				...ApiErrors.RATE_LIMITED.body,
				instance: "/api/v1/auth/login-attempts",
			}),
		}),
	);
	await unlock(page, user.password);
	await expect(page.getByTestId("unlock-said")).toHaveText(
		uiText("unlock_pause"),
	);
	await expect(page.getByTestId("unlock-pause")).toHaveText(
		uiText("unlock_pause_seconds", { seconds: 2 }),
	);
	await expect(page.locator("#password")).toBeDisabled();
	await expect(page.getByTestId("unlock-submit")).toBeDisabled();

	await page.unroute(attempts);
	await expect(page.getByTestId("unlock-said")).toHaveText(
		uiText("unlock_pause_over"),
	);
	await expect(page.locator("#password")).toBeFocused();
	await unlock(page, user.password);
	await page.waitForURL("**/vaults", { timeout: SIGN_IN_MS });
});

test("the locked page gives nothing away about the Items", async ({ page }) => {
	test.setTimeout(SIGN_IN_MS * 2 + COLD_START_MS);
	await signIn(page, user);
	const rows = page.locator("main ul[aria-hidden] li");
	const lock = async () => {
		await page.getByTestId("user-menu").click();
		await page.getByTestId("lock-button").click();
		await expect(page.getByTestId("unlock-form")).toBeVisible();
		return rows.evaluateAll((all) =>
			all.map((row) =>
				[...row.children].map((part) => (part as HTMLElement).style.width),
			),
		);
	};
	const before = await lock();
	expect(before).toHaveLength(12);

	await unlock(page, user.password);
	await waitForAppReady(page);
	await createItem(page, "secure-note", async (sheet) => {
		await sheet
			.locator("#title")
			.fill("A name that is much longer than any of the others");
	});
	expect(await lock()).toEqual(before);
});

test("a wrong master password is refused and keeps the user on /login", async ({
	page,
}) => {
	test.setTimeout(SIGN_IN_MS + COLD_START_MS);

	await page.goto("/login");
	await enterCredentials(page, {
		...user,
		password: `${user.password}-wrong`,
	});

	await expect(page.getByRole("alert")).toHaveText(uiText("sign_in_wrong"), {
		timeout: SIGN_IN_MS,
	});
	await expect(page.locator("#password")).toBeFocused();
	await expect(page).toHaveURL(/\/login/);
	// Nothing was unlocked: no Account reached this Device.
	const { local, session } = await browserStorage(page);
	expect(local.bittery_runtime_account_id).toBeUndefined();
	expect(
		[...Object.keys(local), ...Object.keys(session)].filter((key) =>
			key.startsWith(`${RUNTIME_STORAGE_PREFIX}account:`),
		),
	).toEqual([]);
});

test("a Server that does not answer is no reason to ask for anything", async ({
	page,
}) => {
	await page.route("**/registration-status", (route) => route.abort());
	await page.goto("/login");
	await expect(
		page.getByRole("heading", { name: uiText("outside_silent_title") }),
	).toBeFocused({ timeout: COLD_START_MS });
	await expect(page.getByRole("textbox")).toHaveCount(0);

	await page.unroute("**/registration-status");
	await page
		.getByRole("button", { name: uiText("outside_silent_retry") })
		.click();
	await expect(page.getByTestId("signin-form")).toBeVisible();
});

test("signing out removes the account from the device and forces a full sign-in", async ({
	page,
}) => {
	test.setTimeout(SIGN_IN_MS + COLD_START_MS);

	await signIn(page, user);
	expect(
		(await browserStorage(page)).local.bittery_runtime_account_id,
	).toBeTruthy();

	await signOut(page);

	const form = page.getByTestId("signin-form");
	await expect(form).toBeVisible({ timeout: COLD_START_MS });
	await expect(form.locator("#email")).toHaveValue("");
	// Sign-out on web removes the account outright, so no Secret Key is left for
	// the next person at this browser profile.
	const { local, session } = await browserStorage(page);
	expect(local.bittery_runtime_account_id).toBeUndefined();
	expect(
		[...Object.keys(local), ...Object.keys(session)].filter((key) =>
			key.startsWith(`${RUNTIME_STORAGE_PREFIX}account:`),
		),
	).toEqual([]);
});

test("an expired session keeps password-only Quick Unlock available", async ({
	page,
}) => {
	test.setTimeout(SIGN_IN_MS + COLD_START_MS);

	await signIn(page, user);
	// The Server decides when a Session ends, and a Session lives longer than a test.
	runE2eSql(
		`UPDATE session SET expires_at = now() - interval '1 day' WHERE user_id = (SELECT id FROM "user" WHERE email = '${sqlString(user.email)}')`,
	);

	await page.goto("/login");
	await expect(page.getByTestId("unlock-form")).toBeVisible({
		timeout: COLD_START_MS,
	});
	await unlock(page, user.password);
	await page.waitForURL("**/vaults", { timeout: SIGN_IN_MS });
	await waitForAppReady(page);
});

test("a new document asks for the master password and leads back to its page with the search parameters", async ({
	page,
}) => {
	test.setTimeout(SIGN_IN_MS * 3 + COLD_START_MS);
	await signIn(page, user);

	const devices = page.getByTestId("setting-card");
	const address = "/settings?setting=devices";
	await reloadRoute(page, address, user.password, devices);
	await page.reload();
	await unlock(page, user.password);
	await expect(devices).toBeVisible({ timeout: SIGN_IN_MS });
	expect(new URL(page.url()).search).toBe("?setting=devices");

	// Anybody can write a link to the login page. It never leads out of the app.
	await page.goto("/login?redirect=%2F%2Fevil.example%2Fvaults");
	await unlock(page, user.password);
	await page.waitForURL("**/vaults", { timeout: SIGN_IN_MS });
	await waitForAppReady(page);
});

test("a deep link on a new device lands on its page after the sign-in, which only then says what is there", async ({
	page,
}) => {
	test.setTimeout(SIGN_IN_MS + COLD_START_MS);
	let answer = () => {};
	const loaded = new Promise<void>((resolve) => {
		answer = resolve;
	});
	let tries = 0;
	await page.route("**/api/v1/sync/bootstrap*", async (route) => {
		tries += 1;
		// The sign-in waits for the first try, and the page for all others.
		if (tries === 1) return route.abort();
		await loaded;
		await route.continue();
	});

	await page.goto("/vaults");
	await page.waitForURL(/\/login/, { timeout: COLD_START_MS });
	await enterCredentials(page, user);

	await page.waitForURL(/\/vaults/, { timeout: SIGN_IN_MS });
	await expect(page.getByText(uiText("items_loading"))).toBeAttached();
	await expect(page.getByText(uiText("welcome_text"))).toHaveCount(0);
	answer();
	await waitForAppReady(page);
	await expect(page.getByText(uiText("items_loading"))).toHaveCount(0);
});

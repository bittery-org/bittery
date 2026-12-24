import type { Page } from "@playwright/test";
import { nanoid } from "nanoid";
import {
	enterCredentials,
	expect,
	generateTestUser,
	readSheet,
	saveEmergencyKit,
	saveSheet,
	signIn,
	signUp,
	type TestUser,
	test,
	waitForAppReady,
} from "../fixtures/auth";
import { runE2eSql, sqlString } from "../fixtures/e2e-database";
import { uiText, uiTextIn } from "../fixtures/messages";
import {
	confirmEmailChange,
	enterEmailCode,
	requestEmailChange,
	takeNewKit,
} from "../fixtures/settings";
import {
	createItem,
	createVault,
	gotoRoute,
	itemRow,
	openAllItems,
	openSetting,
	openSettings,
	openVault,
	reloadRoute,
	settingsPage,
	toastWithText,
	unlock,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

/**
 * `/settings` end to end: the profile it shows, the devices it manages, the
 * preferences it stores locally, the changes of email, master password and Secret
 * Key, which all keep this device signed in, and the deletion.
 *
 * ONE signup for the whole file, in `beforeAll` on a throwaway context. Every
 * test after it pays only for a sign-in, which is the cheaper half of the
 * crypto (one SRP handshake instead of a handshake plus RSA keygen).
 *
 * The order below is not cosmetic, and moving a test breaks the one after it:
 *
 *  - Each credential change rewrites `user`, so the tests that change email,
 *    password and Secret Key have to run in that order and every later test
 *    signs in with what the previous one left behind.
 *  - Changing the email, the password or the Secret Key ends the Recovery Key, so what the settings
 *    say about the kit of the signup has to come before any of them.
 *  - Regenerating the Secret Key signs every *other* session out, so the device
 *    test has to come before it.
 *  - Deleting the account destroys it, so it is last.
 *
 * Every test uses the `page` fixture, which is a fresh browser context: a
 * context that already holds this account renders the one-field quick-unlock
 * form, which has no Secret Key input at all.
 */

/** One SRP sign-in plus the page's own work. */
const TEST_BUDGET_MS = 180000;

/**
 * A sign-in, a client-side re-encryption of every vault key, and a second
 * sign-in with the new credential.
 */
const CREDENTIAL_CHANGE_BUDGET_MS = 300000;

const RUNTIME_STORAGE_PREFIX = "bittery:runtime:platform-storage:";

/** Rewritten in place by each credential test; later tests sign in with it. */
let user: TestUser;

test.beforeAll(async ({ browser }) => {
	test.setTimeout(300000);
	const context = await browser.newContext();
	try {
		user = await signUp(await context.newPage(), generateTestUser());
	} finally {
		await context.close();
	}
});

/** Open the deletion and fill in what it asks for. */
async function openDeletion(page: Page, account: TestUser) {
	await openSettings(page);
	const card = await openSetting(page, "delete");
	await card.locator("#delete-password").fill(account.password);
	return card;
}

/** What the Runtime stores in this browser about any Account. */
function runtimeAccountKeys(page: Page): Promise<string[]> {
	return page.evaluate(
		(prefix) =>
			[localStorage, sessionStorage]
				.flatMap((store) => Object.keys(store))
				.filter((key) => key.startsWith(prefix))
				.sort(),
		`${RUNTIME_STORAGE_PREFIX}account:`,
	);
}

async function expectAccountDeleted(page: Page): Promise<void> {
	await expect(toastWithText(page, uiText("account_deleted"))).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
}

/** The Secret Key hint the server keeps: the key's first two segments. */
function secretKeyHint(secretKey: string): string {
	return secretKey.split("-").slice(0, 2).join("-");
}

/**
 * Every 401 the Server answers on any API path, from here on. The cards are closed at first and read
 * only while they are open, so none may answer 401.
 */
function recordApiUnauthorized(page: Page): string[] {
	const unauthorized: string[] = [];
	page.on("response", (response) => {
		const { pathname } = new URL(response.url());
		if (pathname.startsWith("/api/") && response.status() === 401)
			unauthorized.push(`${response.request().method()} ${pathname}`);
	});
	return unauthorized;
}

/** The Account menu names the signed-in User. Opens it, reads it and closes it again. */
async function expectAccountMenuNames(
	page: Page,
	...words: string[]
): Promise<void> {
	const menu = page.getByRole("menu");
	// The menu that led here may still be fading, with the same words in it.
	await expect(menu).toHaveCount(0);
	await page.getByTestId("user-menu").click();
	for (const word of words) await expect(menu).toContainText(word);
	await page.keyboard.press("Escape");
	await expect(menu).toHaveCount(0);
}

test("the settings begin with the person, who can change their name", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const unauthorized = recordApiUnauthorized(page);
	await signIn(page, user);
	await openSettings(page);
	const person = settingsPage(page);
	await expect(person).toContainText(user.name);
	await expect(person).toContainText(user.email);

	const card = await openSetting(page, "person");
	const name = card.locator("#setting-name");
	await expect(name).toBeFocused();
	const save = card.getByRole("button", { name: uiText("save") });
	await name.fill("  ");
	await save.click();
	await expect(card.getByRole("alert")).toHaveText(
		uiText("sign_up_name_title"),
	);
	const newName = `Karla ${nanoid(4)}`;
	await name.fill(newName);
	await save.click();
	await expect(card).toBeHidden({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect(person).toContainText(newName);
	await expectAccountMenuNames(page, newName);
	user = { ...user, name: newName };

	// The hint of the Secret Key tells whoever has two sheets which one is meant.
	await expect(await openSetting(page, "kit")).toContainText(
		secretKeyHint(user.secretKey),
	);

	// Nothing on the page may call the Server without the Runtime's Session.
	expect(unauthorized).toEqual([]);
});

test("without a connection the settings still say who is signed in", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await openSettings(page);
	await expect(settingsPage(page)).toContainText(user.email);

	// What the page needs is loaded; from here the Server is unreachable.
	await page.context().setOffline(true);
	try {
		await openAllItems(page);
		await openSettings(page);
		await expect(settingsPage(page)).toContainText(user.name);
		await expect(settingsPage(page)).toContainText(user.email);
		await expectAccountMenuNames(page, user.name, user.email);
	} finally {
		await page.context().setOffline(false);
	}
});

test("the devices are listed, this one gets a name and another one is signed out", async ({
	page,
	browser,
}) => {
	// Two SRP handshakes: this device, plus the session to revoke.
	test.setTimeout(CREDENTIAL_CHANGE_BUDGET_MS);
	await signIn(page, user);
	// The list, rename and revoke go through the Runtime's own Session.
	const sessionResponses: string[] = [];
	page.context().on("response", (response) => {
		const { pathname } = new URL(response.url());
		if (pathname.startsWith("/api/v1/sessions"))
			sessionResponses.push(
				`${response.status()} ${response.request().method()} ${pathname}`,
			);
	});

	const second = await browser.newContext();
	try {
		await openSettings(page);
		await openSetting(page, "devices");

		const rows = page.getByTestId("device-row");
		const current = page.locator(
			'[data-testid="device-row"][data-device-current="true"]',
		);
		const other = page.locator(
			'[data-testid="device-row"][data-device-current="false"]',
		);
		await expect(current).toHaveCount(1, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		// The list is the account's session history, and every earlier test in this
		// file left a session behind, so the count is only meaningful as a delta.
		const before = await rows.count();

		await signIn(await second.newPage(), user);
		await reloadRoute(page, "/settings", user.password, settingsPage(page));
		await openSetting(page, "devices");
		await expect(rows).toHaveCount(before + 1, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});

		await expect(current).toHaveCount(1);
		await expect(current).toContainText(uiText("device_this"));
		// Only a session that is not this one can be revoked.
		await expect(current.getByTestId("revoke-device-button")).toHaveCount(0);

		const renamed = `E2E Renamed ${nanoid(6)}`;
		await current.getByTestId("rename-device-button").click();
		await current.getByTestId("device-name-input").fill(renamed);
		await page.keyboard.press("Enter");
		await expect(current).toContainText(renamed, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});

		// The list sorts the current session first and the rest by activity, so the
		// first other row is the session the second context just opened.
		const revoked = other.first();
		const revokedId = await revoked.getAttribute("data-device-id");
		await revoked.getByTestId("revoke-device-button").click();
		await page
			.getByTestId("sign-out-device-question")
			.getByRole("button", { name: uiText("device_sign_out") })
			.click();
		await expect(page.getByTestId("device-signed-out")).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});

		await expect(rows).toHaveCount(before, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await expect(
			page.locator(`[data-testid="device-row"][data-device-id="${revokedId}"]`),
		).toHaveCount(0);

		expect(sessionResponses).toContain("200 GET /api/v1/sessions");
		const currentId = await current.getAttribute("data-device-id");
		expect(sessionResponses).toContain(
			`200 PATCH /api/v1/sessions/${currentId}`,
		);
		expect(sessionResponses).toContain(
			`200 DELETE /api/v1/sessions/${revokedId}`,
		);
		expect(
			sessionResponses.filter((response) => response.startsWith("401 ")),
		).toEqual([]);
	} finally {
		await second.close();
	}
});

test("colours and language count at once, and both survive a reload", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await openSettings(page);

	const html = page.locator("html");
	await expect(html).toHaveAttribute("lang", "en");

	await page.getByRole("radio", { name: uiText("colors_dark") }).click();
	await expect(html).toHaveClass(/\bdark\b/);
	expect(await page.evaluate(() => localStorage.getItem("theme"))).toBe("dark");

	// The catalogue decides what German reads like; a hardcoded string here would
	// pin the test to today's translation instead of to the key.
	await page.getByRole("radio", { name: "Deutsch" }).click();
	await expect(html).toHaveAttribute("lang", "de");
	const inGerman = page.getByRole("heading", {
		name: uiTextIn("de", "settings_this_device"),
	});
	await expect(inGerman).toBeVisible();
	expect(
		await page.evaluate(() => localStorage.getItem("bittery.locale")),
	).toBe("de");

	// Both preferences are device-bound, so a reload must not fall back to English.
	await reloadRoute(page, "/settings", user.password, settingsPage(page));
	await expect(html).toHaveAttribute("lang", "de");
	await expect(html).toHaveClass(/\bdark\b/);
	await expect(inGerman).toBeVisible();
	// The header is translated by the same catalogue, not only the settings.
	const vaultsLink = page.getByRole("link", {
		name: uiTextIn("de", "items"),
		exact: true,
	});
	await expect(vaultsLink).toBeVisible();

	// And so is the password generator, in the form of a new login.
	await vaultsLink.click();
	await page
		.getByTestId("vault-nav-link")
		.filter({ hasText: uiText("vault_first_name") })
		.click();
	await page.getByTestId("new-item-button").click();
	const form = page.getByTestId("new-item-dialog");
	const german = (key: string) => uiTextIn("de", key);
	await form
		.getByRole("button", { name: german("form_password_make") })
		.click();
	await expect(form).toContainText(german("form_password_strong"));
	await form
		.getByRole("button", { name: german("form_password_adjust") })
		.click();
	// Words come from the list of the language.
	await form
		.getByRole("radio", { name: german("form_password_words") })
		.click();
	await expect(form).toContainText(german("form_password_fair_words"));
	await expect(form.locator("#password")).toHaveValue(/^[a-zäöüß-]+-\d\d$/);
});

test("whoever has their kit shows it once, and the time until the lock is kept", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await openSettings(page);
	const row = page.getByTestId("setting-kit");
	await expect(row).toContainText(uiText("kit_checked_today"));
	runE2eSql(
		`UPDATE "user" SET kit_checked_at = NULL WHERE email = '${sqlString(user.email)}'`,
	);
	await reloadRoute(page, "/settings", user.password, settingsPage(page));
	await expect(row).toContainText(uiText("kit_made_today"));

	const card = await openSetting(page, "kit");
	await card.getByRole("button", { name: uiText("kit_yes") }).click();
	const typed = card.locator("#last-characters");
	await expect(typed).toBeFocused();
	await typed.fill("AAAAA");
	await page.keyboard.press("Enter");
	await expect(card.getByRole("alert")).toHaveText(uiText("kit_check_wrong"));
	await typed.fill(user.secretKey.slice(-5).toLowerCase());
	await page.keyboard.press("Enter");
	await expect(card).toBeHidden({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect(row).toContainText(uiText("kit_checked_today"));

	const after = (count: number) =>
		page.getByRole("radio", {
			name: uiText("lock_minutes", { count }),
			exact: true,
		});
	await expect(after(10)).toBeChecked();
	await after(30).click();
	await expect(after(30)).toBeChecked();
	// Device-bound, so it has to survive a reload of the route.
	await reloadRoute(page, "/settings", user.password, settingsPage(page));
	await expect(after(30)).toBeChecked({ timeout: VAULT_READY_TIMEOUT_MS });
});

test("Travel mode leaves only what stays, and ends with the master password", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	const vaultName = `Left at home ${nanoid(6)}`;
	const vaultId = await createVault(page, vaultName);
	const link = page.locator(
		`[data-testid="vault-nav-link"][data-vault-id="${vaultId}"]`,
	);
	await expect(link).toBeVisible();

	await openSettings(page);
	const card = await openSetting(page, "travel");
	await card
		.getByRole("button", {
			name: uiText("vault_leave_out", { vault: vaultName }),
		})
		.click();
	await expect(card).toContainText(uiText("travel_goes_one"));
	await card.getByRole("button", { name: uiText("travel_begin") }).click();
	const row = page.getByTestId("setting-travel");
	await expect(row).toContainText(uiText("travel_is_on"), {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await openAllItems(page);
	await expect(page.getByTestId("vault-nav-link").first()).toBeVisible();
	await expect(link).toHaveCount(0);

	await openSettings(page);
	// New credentials need every Vault, so the card says it before somebody fills anything in.
	const blocked = await openSetting(page, "password");
	await expect(blocked).toContainText(uiText("travel_first"));
	await expect(blocked.locator("input")).toHaveCount(0);
	const email = await openSetting(page, "person");
	await expect(email.locator("#setting-email")).toBeDisabled();
	await expect(email).toContainText(uiText("travel_first_email"));
	const end = await openSetting(page, "travel");
	const password = end.locator("#travel-password");
	await password.fill("not the master password");
	await page.keyboard.press("Enter");
	await expect(end.getByRole("alert")).toHaveText(uiText("travel_still_on"), {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await password.fill(user.password);
	await page.keyboard.press("Enter");
	await expect(row).toContainText(uiText("travel_what"), {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await openAllItems(page);
	await expect(link).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
});

test("changing the email re-keys the account and the new address is what signs in", async ({
	page,
	browser,
}) => {
	test.setTimeout(CREDENTIAL_CHANGE_BUDGET_MS);
	await signIn(page, user);
	await openSettings(page);

	const newEmail = `e2e-test-${nanoid(8).toLowerCase()}@test.bittery.com`;
	const change = await requestEmailChange(page, user, newEmail);

	// A wrong code changes nothing, and it can be corrected.
	await enterEmailCode(
		page,
		change.card,
		change.code === "000000" ? "111111" : "000000",
	);
	await expect(change.card.getByRole("alert")).toHaveText(
		uiText("recover_code_wrong"),
		{ timeout: VAULT_READY_TIMEOUT_MS },
	);
	await confirmEmailChange(page, user, newEmail, change);

	user = { ...user, email: newEmail };
	// Whoever does not want the new kit now closes it.
	await page.keyboard.press("Escape");
	await expect(page.getByTestId("new-kit")).toBeHidden();
	// This device stays signed in and shows the new address.
	await expect(settingsPage(page)).toContainText(newEmail);

	// A fresh context: this one still holds the account, so /login would offer the
	// one-field quick-unlock form instead of the full sign-in.
	const next = await browser.newContext();
	try {
		const signedIn = await next.newPage();
		await signIn(signedIn, user);
		await openSettings(signedIn);
		await expect(settingsPage(signedIn)).toContainText(newEmail);
		// Re-deriving the keys under the new address invalidated the Recovery Key.
		await expect(signedIn.getByTestId("setting-kit")).toContainText(
			uiText("kit_is_missing"),
		);
	} finally {
		await next.close();
	}
});

test("changing the master password keeps this device open and replaces the old one", async ({
	page,
	browser,
}) => {
	test.setTimeout(CREDENTIAL_CHANGE_BUDGET_MS);
	await signIn(page, user);
	await openSettings(page);
	const newPassword = `NewTestPassword-${nanoid(6)}!`;
	const card = await openSetting(page, "password");
	await card.locator("#password-current").fill("not the master password");
	await card.locator("#password-next").fill(newPassword);
	await card.locator("#password-again").fill(`${newPassword}!`);
	const submit = card.getByRole("button", { name: uiText("password_change") });
	await submit.click();
	await expect(card.getByRole("alert")).toHaveText(
		uiText("password_not_the_same"),
	);
	await card.locator("#password-again").fill(newPassword);
	await submit.click();
	await expect(card.getByRole("alert")).toHaveText(
		uiText("error_master_password_wrong"),
		{ timeout: VAULT_READY_TIMEOUT_MS },
	);
	await card.locator("#password-current").fill(user.password);
	await submit.click();
	await expect(toastWithText(page, uiText("password_changed"))).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});

	const previousPassword = user.password;
	user = { ...user, password: newPassword };

	const kit = await takeNewKit(page);
	expect(kit.secretKey).toBe(user.secretKey);

	await gotoRoute(page, "/vaults", page.getByTestId("vault-nav-link").first());
	await reloadRoute(page, "/settings", user.password, settingsPage(page));

	const next = await browser.newContext();
	try {
		const signedIn = await next.newPage();

		// The old password must no longer derive the auth key the server holds.
		await signedIn.goto("/login");
		await enterCredentials(signedIn, {
			email: user.email,
			secretKey: user.secretKey,
			password: previousPassword,
		});
		await expect(signedIn.getByRole("alert")).toHaveText(
			uiText("sign_in_wrong"),
			{ timeout: VAULT_READY_TIMEOUT_MS },
		);
		await expect(signedIn).toHaveURL(/\/login/);

		await signIn(signedIn, user);
		await waitForAppReady(signedIn);
	} finally {
		await next.close();
	}
});

test("a Vault that another device creates during a password change stays readable", async ({
	page,
	browser,
}) => {
	test.setTimeout(CREDENTIAL_CHANGE_BUDGET_MS);
	const newPassword = `NewTestPassword-${nanoid(6)}!`;
	const itemTitle = `Made meanwhile ${nanoid(6)}`;
	const otherDevice = await browser.newContext();
	const nextDevice = await browser.newContext();
	try {
		const other = await otherDevice.newPage();
		await signIn(other, user);
		await signIn(page, user);

		// This device has read the Vault keys already when the other one creates the Vault.
		let vaultId = "";
		const answers: number[] = [];
		await page.route("**/api/v1/users/me/password-changes", async (route) => {
			if (vaultId === "") {
				const stored = other.waitForResponse(
					(response) =>
						response.request().method() === "PUT" &&
						/\/vaults\/[^/]+\/items\/[^/]+$/.test(
							new URL(response.url()).pathname,
						) &&
						response.ok(),
				);
				vaultId = await createVault(other, `Meanwhile ${nanoid(6)}`);
				await createItem(other, "secure-note", async (sheet) => {
					await sheet.locator("#title").fill(itemTitle);
				});
				await stored;
			}
			const response = await route.fetch();
			answers.push(response.status());
			await route.fulfill({ response });
		});

		await openSettings(page);
		const card = await openSetting(page, "password");
		await card.locator("#password-current").fill(user.password);
		await card.locator("#password-next").fill(newPassword);
		await card.locator("#password-again").fill(newPassword);
		await card.getByRole("button", { name: uiText("password_change") }).click();
		await expect(page.getByTestId("new-kit")).toBeVisible({
			timeout: 2 * VAULT_READY_TIMEOUT_MS,
		});
		user = { ...user, password: newPassword };
		expect(answers).toEqual([409, 200]);
		await page.keyboard.press("Escape");

		const next = await nextDevice.newPage();
		await signIn(next, user);
		for (const device of [page, next]) {
			await openVault(device, vaultId);
			await expect(itemRow(device, itemTitle)).toBeVisible({
				timeout: VAULT_READY_TIMEOUT_MS,
			});
		}
	} finally {
		await otherDevice.close();
		await nextDevice.close();
	}
});

test("regenerating the Secret Key replaces the one a full sign-in needs", async ({
	page,
	browser,
}) => {
	test.setTimeout(CREDENTIAL_CHANGE_BUDGET_MS);
	await signIn(page, user);
	await openSettings(page);
	const card = await openSetting(page, "kit");
	await card
		.getByRole("button", { name: uiText("kit_make_new_secret"), exact: true })
		.click();
	await card.locator("#kit-password").fill(user.password);
	await page.keyboard.press("Enter");
	await expect(page.getByTestId("new-secret-key")).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	const { secretKey: nextSecretKey = "" } = readSheet(await saveSheet(page));
	const typed = card.locator("#last-characters");
	await typed.fill(user.secretKey.slice(-5));
	const switchNow = card.getByRole("button", {
		name: uiText("secret_key_switch"),
	});
	await switchNow.click();
	await expect(card.getByRole("alert")).toHaveText(
		uiText("secret_key_check_wrong"),
	);
	await typed.fill(nextSecretKey.slice(-5));
	// The Server makes the change, and its reply gets lost. Signing in then tells.
	await page.route(
		"**/api/v1/users/me/secret-key-rotations",
		async (route) => {
			await route.fetch();
			await route.abort("connectionreset");
		},
		{ times: 1 },
	);
	await switchNow.click();

	// The old Recovery Key ended with it, so the whole kit follows. Nobody has to look at it twice.
	await expect(page.getByTestId("new-kit")).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	const kitChecked = page.waitForResponse(
		(response) =>
			response.url().endsWith("/users/me/kit-check") && response.ok(),
		{ timeout: VAULT_READY_TIMEOUT_MS },
	);
	expect((await saveEmergencyKit(page)).secretKey).toBe(nextSecretKey);
	await expect(toastWithText(page, uiText("secret_key_done"))).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});

	const previousSecretKey = user.secretKey;
	expect(nextSecretKey).toMatch(/^A3-/);
	expect(nextSecretKey).not.toBe(previousSecretKey);
	user = { ...user, secretKey: nextSecretKey };

	// The Server hears of the check on its own, after the page has said that it is done.
	await kitChecked;
	await reloadRoute(page, "/settings", user.password, settingsPage(page));
	await expect(page.getByTestId("setting-kit")).toContainText(
		uiText("kit_checked_today"),
		{ timeout: VAULT_READY_TIMEOUT_MS },
	);
	await expect(await openSetting(page, "kit")).toContainText(
		secretKeyHint(nextSecretKey),
	);

	const next = await browser.newContext();
	try {
		const signedIn = await next.newPage();

		// The replaced key derives a different auth key, so the server rejects it.
		await signedIn.goto("/login");
		await enterCredentials(signedIn, {
			email: user.email,
			secretKey: previousSecretKey,
			password: user.password,
		});
		await expect(signedIn.getByRole("alert")).toHaveText(
			uiText("sign_in_wrong"),
			{ timeout: VAULT_READY_TIMEOUT_MS },
		);
		await expect(signedIn).toHaveURL(/\/login/);

		await signIn(signedIn, user);
		await waitForAppReady(signedIn);
	} finally {
		await next.close();
	}
});

test("a lost answer to a deletion is settled with the same request", async ({
	page,
}) => {
	test.setTimeout(CREDENTIAL_CHANGE_BUDGET_MS);
	const disposable = await signUp(page, generateTestUser());
	const requests: string[] = [];
	await page.route("**/api/v1/users/me", async (route) => {
		if (route.request().method() !== "DELETE") return route.continue();
		const { authorization, "idempotency-key": id } = route.request().headers();
		requests.push(`${authorization} ${id}`);
		if (requests.length > 1) return route.continue();
		await route.fetch();
		await route.abort("connectionreset");
	});

	const dialog = await openDeletion(page, disposable);
	await dialog.getByTestId("delete-account-confirm").click();

	await expectAccountDeleted(page);
	expect(requests).toHaveLength(2);
	expect(requests[1]).toBe(requests[0]);
});

test("unlocking says that the Account was deleted if no answer ever came", async ({
	page,
}) => {
	test.setTimeout(CREDENTIAL_CHANGE_BUDGET_MS);
	const disposable = await signUp(page, generateTestUser());
	let sent = 0;
	await page.route("**/api/v1/users/me", async (route) => {
		if (route.request().method() !== "DELETE") return route.continue();
		await route.fetch();
		await route.abort("connectionreset");
		sent += 1;
	});
	const dialog = await openDeletion(page, disposable);
	await dialog.getByTestId("delete-account-confirm").click();
	await expect.poll(() => sent, { timeout: VAULT_READY_TIMEOUT_MS }).toBe(3);

	await page.unroute("**/api/v1/users/me");
	await page.goto("/login");
	await unlock(page, disposable.password);

	await expect(
		toastWithText(page, uiText("error_account_deleted")),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect(page.getByTestId("signin-form")).toBeVisible();
	expect(await runtimeAccountKeys(page)).toEqual([]);
});

test("the notice about the ended Session leads out of the app if the Account was deleted", async ({
	page,
}) => {
	test.setTimeout(CREDENTIAL_CHANGE_BUDGET_MS);
	const disposable = await signUp(page, generateTestUser());
	await page.route("**/api/v1/users/me", async (route) => {
		if (route.request().method() !== "DELETE") return route.continue();
		await route.fetch();
		await route.abort("connectionreset");
	});
	const dialog = await openDeletion(page, disposable);
	await dialog.getByTestId("delete-account-confirm").click();
	await expect(dialog.getByText(uiText("account_delete_unknown"))).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await page.unroute("**/api/v1/users/me");
	await page.keyboard.press("Escape");

	const notice = page.getByTestId("session-ended-notice");
	await expect(notice).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await notice.getByRole("button").click();
	await page.locator("#session-ended-password").fill(disposable.password);
	await page.keyboard.press("Enter");

	await expect(
		toastWithText(page, uiText("error_account_deleted")),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect(page.getByTestId("signin-form")).toBeVisible();
	expect(await runtimeAccountKeys(page)).toEqual([]);
});

test("a refused deletion keeps the Account on the device and can be repeated", async ({
	page,
}) => {
	test.setTimeout(CREDENTIAL_CHANGE_BUDGET_MS);
	const disposable = await signUp(page, generateTestUser());
	const before = await runtimeAccountKeys(page);
	expect(before).not.toEqual([]);
	const requestIds: string[] = [];
	await page.route("**/api/v1/users/me", async (route) => {
		if (route.request().method() !== "DELETE") return route.continue();
		requestIds.push(route.request().headers()["idempotency-key"] ?? "");
		await route.continue(
			requestIds.length > 1
				? {}
				: { postData: JSON.stringify({ confirmEmail: "wrong@example.test" }) },
		);
	});

	const dialog = await openDeletion(page, {
		...disposable,
		password: "not the master password",
	});
	await dialog.getByTestId("delete-account-confirm").click();
	await expect(dialog.getByRole("alert")).toHaveText(
		uiText("error_master_password_wrong"),
		{ timeout: VAULT_READY_TIMEOUT_MS },
	);
	expect(requestIds).toEqual([]);

	await dialog.locator("#delete-password").fill(disposable.password);
	await dialog.getByTestId("delete-account-confirm").click();
	await expect(dialog.getByRole("alert")).toHaveText(
		uiText("account_delete_other_email"),
		{ timeout: VAULT_READY_TIMEOUT_MS },
	);
	expect(await runtimeAccountKeys(page)).toEqual(before);

	await dialog.getByTestId("delete-account-confirm").click();
	await expectAccountDeleted(page);
	expect(new Set(requestIds).size).toBe(2);
});

test("the next start finishes what a deletion left on the device", async ({
	page,
}) => {
	test.setTimeout(CREDENTIAL_CHANGE_BUDGET_MS);
	const disposable = await signUp(page, generateTestUser());
	let deletes = 0;
	await page.route("**/api/v1/users/me", async (route) => {
		if (route.request().method() === "DELETE") deletes += 1;
		await route.continue();
	});
	await page.evaluate((prefix) => {
		const original = Storage.prototype.removeItem;
		Storage.prototype.removeItem = function (key: string) {
			if (key.startsWith(prefix))
				throw new Error("forced Runtime platform tail failure");
			return original.call(this, key);
		};
	}, RUNTIME_STORAGE_PREFIX);
	const dialog = await openDeletion(page, disposable);
	await dialog.getByTestId("delete-account-confirm").click();
	await expect(
		dialog.getByTestId("delete-account-incomplete-areas"),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });

	await page.reload();
	await page.waitForURL((url) => url.pathname === "/login", {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(page.getByTestId("signin-form")).toBeVisible();
	expect(await runtimeAccountKeys(page)).toEqual([]);
	expect(deletes).toBe(1);
});

test("deleting the account destroys it on the server and removes it from the device", async ({
	page,
	browser,
}) => {
	test.setTimeout(CREDENTIAL_CHANGE_BUDGET_MS);
	await signIn(page, user);
	await openSettings(page);
	const card = await openSetting(page, "delete");
	const submit = card.getByTestId("delete-account-confirm");
	await submit.click();
	await expect(card.getByRole("alert")).toHaveText(
		uiText("master_password_missing"),
	);
	await card.locator("#delete-password").fill(user.password);
	await submit.click();
	await expectAccountDeleted(page);
	// `/` bounces an unauthenticated visitor to `/login`.
	await page.waitForURL("**/login", { timeout: VAULT_READY_TIMEOUT_MS });
	expect(
		await page.evaluate(
			(prefix) =>
				[...Object.keys(localStorage), ...Object.keys(sessionStorage)].filter(
					(key) =>
						key === "bittery_runtime_account_id" || key.startsWith(prefix),
				),
			`${RUNTIME_STORAGE_PREFIX}account:`,
		),
	).toEqual([]);

	// The account is gone on the server too, so even a device that never held it
	// cannot sign in.
	const next = await browser.newContext();
	try {
		const signedIn = await next.newPage();
		await signedIn.goto("/login");
		await enterCredentials(signedIn, {
			email: user.email,
			secretKey: user.secretKey,
			password: user.password,
		});
		await expect(signedIn.getByRole("alert")).toHaveText(
			uiText("sign_in_wrong"),
			{ timeout: VAULT_READY_TIMEOUT_MS },
		);
		await expect(signedIn).toHaveURL(/\/login/);
	} finally {
		await next.close();
	}
});

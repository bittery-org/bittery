import type { Page } from "@playwright/test";
import { nanoid } from "nanoid";
import {
	expect,
	generateTestUser,
	signIn,
	signUp,
	type TestUser,
	test,
	waitForAppReady,
} from "../fixtures/auth";
import { uiText, uiTextIn } from "../fixtures/messages";
import {
	confirmEmailChange,
	requestEmailChange,
	submitEmailChange,
} from "../fixtures/settings";
import {
	createItem,
	createVault,
	gotoRoute,
	itemRow,
	openVault,
	reloadRoute,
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
 *  - Changing the email, the password or the Secret Key all clear the account's
 *    Recovery Key server-side, so the "Recovery Key is configured" assertion has
 *    to come before any of them. After each one the page offers a new one.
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
const TRANSITIONAL_CREDENTIAL_SUFFIXES = [
	"session_data",
	"jwt_token",
	"vault_keys",
	"encrypted_private_key",
	"secret_key",
	"pinned_kdf_params",
	"last_biometric_auth",
].map((name) => `_${name}`);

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

/** Open `/settings` and wait for the tab strip, which the header renders last. */
async function openSettings(page: Page): Promise<void> {
	const ready = page.getByTestId("settings-tab-account");
	const liveSettingsLink = page.locator('a[href="/settings"]').first();
	if (await liveSettingsLink.isVisible()) {
		// Runtime startup intentionally restores the Account locked. Preserve the
		// live unlock when the preceding Sign-in already rendered an app route.
		await liveSettingsLink.click();
		await expect(ready).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		return;
	}
	await gotoRoute(page, "/settings", ready);
}

/** Switch to one settings tab and wait for it to become the active one. */
async function openSettingsTab(
	page: Page,
	tab: "account" | "security" | "devices" | "general",
): Promise<void> {
	const trigger = page.getByTestId(`settings-tab-${tab}`);
	await trigger.click();
	await expect(trigger).toHaveAttribute("data-state", "active");
}

/** The accountId every per-account storage key is built from. */
async function activeAccountId(page: Page): Promise<string> {
	const { accountId, runtimeAccountId, webAccountId } = await page.evaluate(
		() => ({
			accountId: localStorage.getItem("bittery_active_account"),
			runtimeAccountId: localStorage.getItem("bittery_runtime_account_id"),
			webAccountId: localStorage.getItem("bittery_web_account_id"),
		}),
	);
	if (!accountId) {
		throw new Error(
			"No active account on this device; the sign-in never finished.",
		);
	}
	if (!webAccountId || !runtimeAccountId || accountId === runtimeAccountId) {
		throw new Error(
			`The signed-in browser must name distinct transitional and Runtime Accounts: active=${accountId}, web=${webAccountId ?? "null"}, runtime=${runtimeAccountId ?? "null"}.`,
		);
	}
	return accountId;
}

/** Open the deletion dialog and fill in everything it asks for. */
async function openDeletion(page: Page, account: TestUser) {
	await openSettings(page);
	await openSettingsTab(page, "general");
	await page
		.getByRole("button", {
			name: uiText("settings_delete_account_dialog_trigger"),
		})
		.click();
	const dialog = page.getByTestId("delete-account-dialog");
	await dialog.locator("#confirmEmail").fill(account.email);
	await dialog
		.locator("#confirmText")
		.fill(uiText("settings_delete_account_dialog_confirm_phrase"));
	await dialog.locator("#deletePassword").fill(account.password);
	return dialog;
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
	await expect(
		toastWithText(page, uiText("settings_delete_account_dialog_toast_deleted")),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
}

/** The Secret Key hint the server keeps: the key's first two segments. */
function secretKeyHint(secretKey: string): string {
	return secretKey.split("-").slice(0, 2).join("-");
}

/** The toast Sonner marks with destructive text; `data-type` is always "default". */
function errorToast(page: Page) {
	return page
		.locator("[data-sonner-toast]")
		.filter({ has: page.locator(".text-destructive") })
		.first();
}

/**
 * Every 401 the Server answers on any API path, from here on. The Account tab renders the
 * key-material ceremony dialogs closed; they read only while open, so none may answer 401.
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

/** The dialog that a change of the email, the master password or the Secret Key opens by itself. */
function recoveryKeyOffer(page: Page) {
	return page.getByTestId("setup-recovery-key-dialog");
}

/** The Account menu in the sidebar footer names the signed-in User. */
function userMenu(page: Page) {
	return page.getByTestId("user-menu");
}

test("the account tab shows the identity signup created, and offers no way to rename it", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const unauthorized = recordApiUnauthorized(page);
	await signIn(page, user);
	await openSettings(page);

	const account = page.getByRole("tabpanel");
	await expect(account.getByText(user.name, { exact: true })).toBeVisible();
	await expect(account.getByText(user.email, { exact: true })).toBeVisible();
	await expect(
		account.getByText(secretKeyHint(user.secretKey), { exact: true }),
	).toBeVisible();
	await expect(userMenu(page)).toContainText(user.name);

	// The Email card is the only one of the three that carries an action. The
	// Name card is display-only and the server exposes no rename at all - see the
	// gap reported for this step.
	await expect(
		account.getByRole("button", {
			name: uiText("settings_change_email_dialog_trigger"),
		}),
	).toBeVisible();
	const nameCard = account
		.locator("div.rounded-lg")
		.filter({ hasText: uiText("settings_field_name") })
		.first();
	await expect(nameCard.getByRole("button")).toHaveCount(0);

	// Runtime Sign-in leaves no legacy credential; nothing on the page may call the
	// Server without the Runtime's Session.
	expect(unauthorized).toEqual([]);
});

test("the account tab and sidebar keep the local identity while the Device is offline", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await openSettings(page);
	await expect(
		page.getByRole("tabpanel").getByText(user.email, { exact: true }),
	).toBeVisible();

	// The route chunks are loaded; from here the Server is unreachable.
	await page.context().setOffline(true);
	try {
		// Re-render the Account tab from scratch while offline.
		await openSettingsTab(page, "general");
		await openSettingsTab(page, "account");
		const account = page.getByRole("tabpanel");
		await expect(account.getByText(user.name, { exact: true })).toBeVisible();
		await expect(account.getByText(user.email, { exact: true })).toBeVisible();
		await expect(
			account.getByText(secretKeyHint(user.secretKey), { exact: true }),
		).toBeVisible();
		await expect(userMenu(page)).toContainText(user.name);
		await expect(userMenu(page)).toContainText(user.email);
	} finally {
		await page.context().setOffline(false);
	}
});

test("the devices tab lists every session, renames this one and revokes another", async ({
	page,
	browser,
}) => {
	// Two SRP handshakes: this device, plus the session to revoke.
	test.setTimeout(CREDENTIAL_CHANGE_BUDGET_MS);
	await signIn(page, user);
	// The list, rename and revoke go through the Runtime's own Session: after a Runtime
	// Sign-in there is no legacy token, so a legacy caller would answer 401 here.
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
		await openSettingsTab(page, "devices");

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
		await reloadRoute(
			page,
			"/settings",
			user.password,
			page.getByTestId("settings-tab-account"),
		);
		await openSettingsTab(page, "devices");
		await expect(rows).toHaveCount(before + 1, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});

		await expect(current).toHaveCount(1);
		await expect(current).toContainText(
			uiText("settings_devices_badge_current"),
		);
		// Only a session that is not this one can be revoked.
		await expect(current.getByTestId("revoke-device-button")).toHaveCount(0);

		// The rename trigger is an unlabelled icon button; the revoke button next to
		// it is the only one in the row that carries a testid.
		const renamed = `E2E Renamed ${nanoid(6)}`;
		await current
			.locator('button:not([data-testid="revoke-device-button"])')
			.click();
		const renameDialog = page.getByRole("dialog", {
			name: uiText("settings_devices_rename_dialog_title"),
		});
		await expect(renameDialog).toBeVisible();
		await renameDialog.locator("#deviceName").fill(renamed);
		await renameDialog
			.getByRole("button", {
				name: uiText("settings_devices_rename_dialog_action_submit"),
			})
			.click();
		await expect(
			toastWithText(page, uiText("settings_devices_toast_rename_success")),
		).toBeVisible();
		await expect(current).toContainText(renamed, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});

		// Revoking is a two-step confirmation: the testid marks the trigger.
		// The list sorts the current session first and the rest by activity, so the
		// first other row is the session the second context just opened.
		const revoked = other.first();
		const revokedId = await revoked.getAttribute("data-device-id");
		await revoked.getByTestId("revoke-device-button").click();
		const confirm = page.getByRole("alertdialog");
		await expect(confirm).toContainText(
			uiText("settings_devices_revoke_dialog_title"),
		);
		await confirm
			.getByRole("button", {
				name: uiText("settings_devices_revoke_dialog_action_submit"),
			})
			.click();
		await expect(
			toastWithText(page, uiText("settings_devices_toast_revoke_success")),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });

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

test("the general tab switches theme and locale, and both survive a reload", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await openSettings(page);
	await openSettingsTab(page, "general");

	const html = page.locator("html");
	await expect(html).toHaveAttribute("lang", "en");

	await page
		.getByRole("combobox", {
			name: uiText("settings_general_appearance_title"),
		})
		.click();
	await page
		.getByRole("option", { name: uiText("settings_theme_dark") })
		.click();
	await expect(html).toHaveClass(/\bdark\b/);
	expect(await page.evaluate(() => localStorage.getItem("theme"))).toBe("dark");

	// The catalogue decides what German reads like; a hardcoded string here would
	// pin the test to today's translation instead of to the key.
	await page
		.getByRole("combobox", { name: uiText("settings_general_language_title") })
		.click();
	await page.getByRole("option", { name: uiText("i18n_language_de") }).click();
	await expect(html).toHaveAttribute("lang", "de");
	await expect(
		page.getByRole("heading", {
			name: uiTextIn("de", "settings_page_hero_heading"),
		}),
	).toBeVisible();
	await expect(page.getByTestId("settings-tab-security")).toContainText(
		uiTextIn("de", "settings_tab_security"),
	);
	expect(
		await page.evaluate(() => localStorage.getItem("bittery.locale")),
	).toBe("de");

	// Both preferences are device-bound, so a reload must not fall back to English.
	await reloadRoute(
		page,
		"/settings",
		user.password,
		page.getByTestId("settings-tab-account"),
	);
	await expect(html).toHaveAttribute("lang", "de");
	await expect(html).toHaveClass(/\bdark\b/);
	await expect(
		page.getByRole("heading", {
			name: uiTextIn("de", "settings_page_hero_heading"),
		}),
	).toBeVisible();
	// The sidebar is translated by the same catalogue, not only the settings page.
	const vaultsLink = page.getByRole("link", {
		name: uiTextIn("de", "nav_item_vaults"),
	});
	await expect(vaultsLink).toBeVisible();

	// And so is the password generator, in the form of a new login.
	await vaultsLink.click();
	await page
		.getByTestId("vault-nav-link")
		.filter({ hasText: "Personal" })
		.click();
	await page.getByTestId("new-item-button").click();
	const sheet = page.getByTestId("create-item-sheet");
	await sheet.getByTestId("item-category-login").click();
	await sheet
		.getByRole("button", {
			name: uiTextIn(
				"de",
				"vaults_detail_items_form_login_action_generate_password",
			),
		})
		.click();
	for (const key of [
		"password_generator_title",
		"password_generator_strength_strong",
		"password_generator_symbols",
	])
		await expect(
			page.getByText(uiTextIn("de", key), { exact: true }),
		).toBeVisible();
	await page
		.getByRole("button", {
			name: uiTextIn("de", "password_generator_action_use"),
		})
		.click();
	await expect(sheet.locator("#password")).not.toHaveValue("");
});

test("the security tab reports the Recovery Key signup configured and stores an auto-lock choice", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await openSettings(page);
	await openSettingsTab(page, "security");

	const security = page.getByRole("tabpanel");
	// A normal signup writes a Recovery Key, so this is the regenerate dialog
	// rather than the setup one. Only the dialog's content carries a testid, so
	// the trigger's copy is what tells the two apart.
	await expect(
		security.getByText(uiText("settings_security_recovery_key_configured")),
	).toBeVisible();
	const regenerateRecoveryKey = security.getByRole("button", {
		name: uiText("settings_recovery_key_regenerate_trigger"),
	});
	await expect(regenerateRecoveryKey).toBeVisible();
	await regenerateRecoveryKey.click();
	await expect(
		page.getByTestId("regenerate-recovery-key-dialog"),
	).toBeVisible();
	await page.keyboard.press("Escape");
	await expect(page.getByTestId("regenerate-recovery-key-dialog")).toBeHidden();

	// Auto-lock is the tab's only Select; Radix unmounts the other tabs' content.
	const autoLock = security.getByRole("combobox");
	await expect(autoLock).toContainText(
		uiText("settings_auto_lock_option_minutes_plural", { count: 10 }),
	);
	await autoLock.click();
	await page
		.getByRole("option", {
			name: uiText("settings_auto_lock_option_minutes_plural", { count: 30 }),
		})
		.click();
	await expect(
		toastWithText(page, uiText("settings_auto_lock_toast_updated")),
	).toBeVisible();

	// Device-bound, so it has to survive a reload of the route.
	await reloadRoute(
		page,
		"/settings",
		user.password,
		page.getByTestId("settings-tab-account"),
	);
	await openSettingsTab(page, "security");
	await expect(page.getByRole("tabpanel").getByRole("combobox")).toContainText(
		uiText("settings_auto_lock_option_minutes_plural", { count: 30 }),
		{ timeout: VAULT_READY_TIMEOUT_MS },
	);
});

test("changing the email re-keys the account and the new address is what signs in", async ({
	page,
	browser,
}) => {
	test.setTimeout(CREDENTIAL_CHANGE_BUDGET_MS);
	await signIn(page, user);
	await openSettings(page);

	const newEmail = `e2e-test-${nanoid(8).toLowerCase()}@test.bittery.com`;
	const { dialog, code } = await requestEmailChange(page, user, newEmail);

	// A wrong code changes nothing, and nothing that was typed is lost.
	const wrongCode = code === "000000" ? "111111" : "000000";
	await dialog.locator("#emailChangeCode").fill(wrongCode);
	await submitEmailChange(dialog);
	await expect(
		toastWithText(page, uiText("auth_recover_toast_code_invalid_or_expired")),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect(dialog.locator("#newEmail")).toHaveValue(newEmail);
	await expect(dialog.locator("#emailChangePassword")).toHaveValue(
		user.password,
	);
	await expect(dialog.locator("#emailChangeCode")).toHaveValue(wrongCode);

	await confirmEmailChange(page, user, dialog, code);

	user = { ...user, email: newEmail };
	await recoveryKeyOffer(page)
		.getByRole("button", { name: uiText("settings_recovery_key_offer_later") })
		.click();
	await expect(recoveryKeyOffer(page)).toBeHidden();
	// This device stays signed in and shows the new address.
	await expect(
		page.getByRole("tabpanel").getByText(newEmail, { exact: true }),
	).toBeVisible();

	// A fresh context: this one still holds the account, so /login would offer the
	// one-field quick-unlock form instead of the full sign-in.
	const next = await browser.newContext();
	try {
		const signedIn = await next.newPage();
		await signIn(signedIn, user);
		await openSettings(signedIn);
		await expect(
			signedIn.getByRole("tabpanel").getByText(newEmail, { exact: true }),
		).toBeVisible();
		// Re-deriving the keys under the new address invalidated the Recovery Key.
		await openSettingsTab(signedIn, "security");
		await expect(
			signedIn.getByRole("button", {
				name: uiText("settings_recovery_key_setup_trigger"),
			}),
		).toBeVisible();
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
	await openSettingsTab(page, "security");

	const newPassword = `NewTestPassword-${nanoid(6)}!`;
	await page
		.getByRole("button", {
			name: uiText("settings_change_password_dialog_trigger"),
		})
		.click();
	const dialog = page.getByTestId("change-password-dialog");
	await expect(dialog).toBeVisible();
	const submit = dialog.getByRole("button", {
		name: uiText("settings_change_password_dialog_action_submit"),
	});
	await dialog.locator("#currentPassword").fill("not the master password");
	await dialog.locator("#newPassword").fill(newPassword);
	await dialog.locator("#confirmPassword").fill(newPassword);
	await submit.click();
	await expect(
		toastWithText(page, uiText("error_master_password_wrong")),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await dialog.locator("#currentPassword").fill(user.password);
	await submit.click();

	await expect(
		toastWithText(
			page,
			uiText("settings_change_password_dialog_toast_changed"),
		),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });

	const previousPassword = user.password;
	user = { ...user, password: newPassword };

	const offer = recoveryKeyOffer(page);
	await offer.locator("#currentPassword").fill(newPassword);
	await offer
		.getByRole("button", {
			name: uiText("settings_recovery_key_setup_action_generate"),
		})
		.click();
	await expect(offer.getByTestId("new-key-value")).toHaveText(/^R1-/, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await offer.locator('input[type="checkbox"]').check();
	await offer
		.getByRole("button", {
			name: uiText("settings_recovery_key_setup_action_confirm"),
		})
		.click();
	await expect(offer).toBeHidden({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect(
		page
			.getByRole("tabpanel")
			.getByText(uiText("settings_security_recovery_key_configured")),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });

	await gotoRoute(page, "/vaults", page.getByTestId("vault-nav-link").first());
	await reloadRoute(
		page,
		"/settings",
		user.password,
		page.getByTestId("settings-tab-account"),
	);

	const next = await browser.newContext();
	try {
		const signedIn = await next.newPage();

		// The old password must no longer derive the auth key the server holds.
		await signedIn.goto("/login");
		await expect(signedIn.locator("#secretKey")).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await signedIn.locator("#email").fill(user.email);
		await signedIn.locator("#secretKey").fill(user.secretKey);
		await signedIn.locator("#password").fill(previousPassword);
		await signedIn
			.getByRole("button", { name: "Sign In", exact: true })
			.click();
		await expect(errorToast(signedIn)).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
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
		await openSettingsTab(page, "security");
		await page
			.getByRole("button", {
				name: uiText("settings_change_password_dialog_trigger"),
			})
			.click();
		const dialog = page.getByTestId("change-password-dialog");
		await dialog.locator("#currentPassword").fill(user.password);
		await dialog.locator("#newPassword").fill(newPassword);
		await dialog.locator("#confirmPassword").fill(newPassword);
		await dialog
			.getByRole("button", {
				name: uiText("settings_change_password_dialog_action_submit"),
			})
			.click();
		await expect(recoveryKeyOffer(page)).toBeVisible({
			timeout: 2 * VAULT_READY_TIMEOUT_MS,
		});
		user = { ...user, password: newPassword };
		expect(answers).toEqual([409, 200]);
		await recoveryKeyOffer(page)
			.getByRole("button", {
				name: uiText("settings_recovery_key_offer_later"),
			})
			.click();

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
	await openSettingsTab(page, "security");

	await page
		.getByRole("button", {
			name: uiText("settings_secret_key_regenerate_trigger"),
		})
		.click();
	const dialog = page.getByTestId("regenerate-secret-key-dialog");
	await expect(dialog).toBeVisible();
	await dialog.locator("#currentPassword").fill(user.password);
	await dialog
		.getByRole("button", {
			name: uiText("settings_secret_key_regenerate_action_generate"),
		})
		.click();

	await expect(
		dialog.getByText(uiText("settings_secret_key_regenerate_display_title")),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	const nextSecretKey = (
		await dialog.getByTestId("new-key-value").innerText()
	).trim();
	await dialog.locator('input[type="checkbox"]').check();
	// The Server makes the change, and its reply gets lost. Signing in then tells.
	await page.route(
		"**/api/v1/users/me/secret-key-rotations",
		async (route) => {
			await route.fetch();
			await route.abort("connectionreset");
		},
		{ times: 1 },
	);
	await dialog
		.getByRole("button", {
			name: uiText("settings_secret_key_regenerate_action_confirm"),
		})
		.click();
	await expect(
		toastWithText(
			page,
			uiText("settings_secret_key_regenerate_toast_regenerated"),
		),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });

	const previousSecretKey = user.secretKey;
	expect(nextSecretKey).toMatch(/^A3-/);
	expect(nextSecretKey).not.toBe(previousSecretKey);
	user = { ...user, secretKey: nextSecretKey };

	await reloadRoute(
		page,
		"/settings",
		user.password,
		page.getByTestId("settings-tab-account"),
	);
	await expect(
		page
			.getByRole("tabpanel")
			.getByText(secretKeyHint(nextSecretKey), { exact: true }),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });

	const next = await browser.newContext();
	try {
		const signedIn = await next.newPage();

		// The replaced key derives a different auth key, so the server rejects it.
		await signedIn.goto("/login");
		await expect(signedIn.locator("#secretKey")).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await signedIn.locator("#email").fill(user.email);
		await signedIn.locator("#secretKey").fill(previousSecretKey);
		await signedIn.locator("#password").fill(user.password);
		await signedIn
			.getByRole("button", { name: "Sign In", exact: true })
			.click();
		await expect(errorToast(signedIn)).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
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
	const form = page.getByTestId("signin-form");
	await expect(form.locator("#email")).toBeDisabled();
	await unlock(page, disposable.password);

	await expect(
		toastWithText(page, uiText("error_account_deleted")),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect(form.locator("#email")).toBeEnabled();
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
	await expect(
		dialog.getByText(uiText("settings_delete_account_dialog_unknown")),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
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
	await expect(page.getByTestId("signin-form").locator("#email")).toBeEnabled();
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
	await expect(
		toastWithText(page, uiText("error_master_password_wrong")),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	expect(requestIds).toEqual([]);

	await dialog.locator("#deletePassword").fill(disposable.password);
	await dialog.getByTestId("delete-account-confirm").click();
	await expect(
		toastWithText(
			page,
			uiText("settings_delete_account_dialog_toast_email_mismatch"),
		),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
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
	await expect(page.getByTestId("signin-form").locator("#email")).toBeEnabled();
	expect(await runtimeAccountKeys(page)).toEqual([]);
	expect(deletes).toBe(1);
});

test("deleting the account destroys it on the server and removes it from the device", async ({
	page,
	browser,
}) => {
	test.setTimeout(CREDENTIAL_CHANGE_BUDGET_MS);
	await signIn(page, user);
	const accountId = await activeAccountId(page);
	const removedRuntimeAccountId = await page.evaluate(() =>
		localStorage.getItem("bittery_runtime_account_id"),
	);
	if (!removedRuntimeAccountId) {
		throw new Error("Sign-in did not persist the Runtime Account id.");
	}
	await openSettings(page);
	await openSettingsTab(page, "general");

	await page
		.getByRole("button", {
			name: uiText("settings_delete_account_dialog_trigger"),
		})
		.click();
	const dialog = page.getByTestId("delete-account-dialog");
	await expect(dialog).toBeVisible();

	const submit = dialog.getByRole("button", {
		name: uiText("settings_delete_account_dialog_action_submit"),
	});
	// All of it is required: the address, the exact phrase and the master password.
	await expect(submit).toBeDisabled();
	await dialog.locator("#confirmEmail").fill(user.email);
	await expect(submit).toBeDisabled();
	await dialog
		.locator("#confirmText")
		.fill(uiText("settings_delete_account_dialog_confirm_phrase"));
	await expect(submit).toBeDisabled();
	await dialog.locator("#deletePassword").fill(user.password);
	await expect(submit).toBeEnabled();
	await submit.click();
	await expectAccountDeleted(page);
	// `/` bounces an unauthenticated visitor to `/login`.
	await page.waitForURL("**/login", { timeout: VAULT_READY_TIMEOUT_MS });
	const removedShape = await page.evaluate(
		({
			forbiddenSuffixes,
			removedAccountId,
			runtimeAccountId,
			runtimePrefix,
		}) => {
			const rawAccounts = localStorage.getItem("bittery_accounts_list");
			const accounts = rawAccounts
				? (JSON.parse(rawAccounts) as {
						version?: number;
						accounts?: Array<{ accountId: string }>;
					})
				: null;
			const accountPrefix = `bittery_account_${removedAccountId}_`;
			const runtimeAccountPrefix = `${runtimePrefix}account:${new TextEncoder().encode(runtimeAccountId).byteLength}:${runtimeAccountId}:`;
			const matchingKeys = (store: Storage, prefix: string) =>
				Object.keys(store)
					.filter((key) => key.startsWith(prefix))
					.sort();
			const transitionalCredentialKeys = (store: Storage) =>
				Object.keys(store)
					.filter((key) => key.startsWith("bittery_account_"))
					.filter((key) =>
						forbiddenSuffixes.some((suffix) => key.endsWith(suffix)),
					)
					.sort();
			return {
				activeAccountId: localStorage.getItem("bittery_active_account"),
				accounts,
				webAccountId: localStorage.getItem("bittery_web_account_id"),
				runtimeAccountId: localStorage.getItem("bittery_runtime_account_id"),
				localAccountKeys: matchingKeys(localStorage, accountPrefix),
				sessionAccountKeys: matchingKeys(sessionStorage, accountPrefix),
				localRuntimeAccountKeys: matchingKeys(
					localStorage,
					runtimeAccountPrefix,
				),
				sessionRuntimeAccountKeys: matchingKeys(
					sessionStorage,
					runtimeAccountPrefix,
				),
				localTransitionalCredentialKeys:
					transitionalCredentialKeys(localStorage),
				sessionTransitionalCredentialKeys:
					transitionalCredentialKeys(sessionStorage),
			};
		},
		{
			forbiddenSuffixes: TRANSITIONAL_CREDENTIAL_SUFFIXES,
			removedAccountId: accountId,
			runtimeAccountId: removedRuntimeAccountId,
			runtimePrefix: RUNTIME_STORAGE_PREFIX,
		},
	);
	expect(removedShape).toEqual({
		activeAccountId: null,
		accounts: { version: 2, accounts: [] },
		webAccountId: null,
		runtimeAccountId: null,
		localAccountKeys: [],
		sessionAccountKeys: [],
		localRuntimeAccountKeys: [],
		sessionRuntimeAccountKeys: [],
		localTransitionalCredentialKeys: [],
		sessionTransitionalCredentialKeys: [],
	});

	// The account is gone on the server too, so even a device that never held it
	// cannot sign in.
	const next = await browser.newContext();
	try {
		const signedIn = await next.newPage();
		await signedIn.goto("/login");
		await expect(signedIn.locator("#secretKey")).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await signedIn.locator("#email").fill(user.email);
		await signedIn.locator("#secretKey").fill(user.secretKey);
		await signedIn.locator("#password").fill(user.password);
		await signedIn
			.getByRole("button", { name: "Sign In", exact: true })
			.click();
		await expect(errorToast(signedIn)).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await expect(signedIn).toHaveURL(/\/login/);
	} finally {
		await next.close();
	}
});

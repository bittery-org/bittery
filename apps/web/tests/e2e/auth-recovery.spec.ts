import type { Locator, Page } from "@playwright/test";
import {
	expect,
	generateTestUser,
	signIn,
	signOut,
	signUp,
	type TestUser,
	test,
	vaultsOpenedByTypeScript,
} from "../fixtures/auth";
import { mailOutboxNow, waitForCode } from "../fixtures/mail-outbox";
import { uiText } from "../fixtures/messages";
import { confirmEmailChange, requestEmailChange } from "../fixtures/settings";
import { appShell, gotoRoute } from "../fixtures/vault";

/**
 * Account recovery end to end: regenerate the Recovery Key in Settings, change
 * the email address, reset the master password through `/recover` with the emailed code, and
 * sign in on a clean device with the credentials that came out of it.
 *
 * `/recover` takes the Recovery Key from Settings if that test passed, and the
 * one from the Emergency Kit otherwise, so it is covered either way.
 */

/** Vite's first paint of a route on a cold dev server. */
const COLD_START_MS = 60000;

/** One SRP handshake or one master-key re-derivation. */
const KEY_WORK_MS = 120000;

let user: TestUser;
/** The newest Recovery Key, which `/recover` then has to accept. */
let recoveryKey: string;
/** Email plus the password and Secret Key that recovery replaced them with. */
let recoveredUser: TestUser;

test.beforeAll(async ({ browser }) => {
	test.setTimeout(300000);
	const context = await browser.newContext();
	try {
		const page = await context.newPage();
		user = await signUp(page, generateTestUser());
		recoveryKey = user.recoveryKey ?? "";
	} finally {
		await context.close();
	}
});

/** Creates the Recovery Key that the open dialog is about, and answers it. */
async function takeNewRecoveryKey(page: Page, dialog: Locator) {
	// It is sealed under the current keys, so it has to prove the password.
	await dialog.locator("#currentPassword").fill(user.password);
	await dialog.locator('button[type="submit"]').click();

	const keyValue = page.getByTestId("new-key-value");
	await expect(keyValue).toBeVisible({ timeout: 30000 });
	const newKey = (await keyValue.innerText()).trim();
	expect(newKey).toMatch(/^R1-/);

	// The new key is only stored once the user confirms they wrote it down.
	const confirm = dialog.locator('[data-slot="dialog-footer"] button').last();
	await expect(confirm).toBeDisabled();
	await dialog.locator('input[type="checkbox"]').check();
	await expect(confirm).toBeEnabled();
	await confirm.click();
	await expect(dialog).toBeHidden({ timeout: KEY_WORK_MS });
	return newKey;
}

test("Settings regenerates the Recovery Key and shows it once", async ({
	page,
}) => {
	test.setTimeout(KEY_WORK_MS * 2);

	await signIn(page, user);
	const securityTab = page.getByTestId("settings-tab-security");
	await gotoRoute(page, "/settings", securityTab);
	await securityTab.click();

	await page
		.getByRole("button", {
			name: uiText("settings_recovery_key_regenerate_trigger"),
		})
		.click();

	const dialog = page.getByTestId("regenerate-recovery-key-dialog");
	await expect(dialog).toBeVisible();
	recoveryKey = await takeNewRecoveryKey(page, dialog);

	await signOut(page);
});

test("a changed email address is the one that recovery then uses", async ({
	page,
}) => {
	test.setTimeout(KEY_WORK_MS * 2);
	await signIn(page, user);
	await gotoRoute(page, "/settings", page.getByTestId("settings-tab-account"));
	const newEmail = generateTestUser().email;
	const { dialog, code } = await requestEmailChange(page, user, newEmail);
	await confirmEmailChange(page, user, dialog, code);
	user = { ...user, email: newEmail };

	// The change ended the old Recovery Key, and the page offers a new one.
	recoveryKey = await takeNewRecoveryKey(
		page,
		page.getByTestId("setup-recovery-key-dialog"),
	);
	await signOut(page);
});

test.describe("recovery", () => {
	test.describe.configure({ mode: "serial" });

	/** The page recovery ended on, for the last test to pick up. */
	let recoveredPage: Page;

	test.afterAll(async () => {
		await recoveredPage?.context().close();
	});

	test("the 5-step /recover flow resets the password and issues a new Secret Key", async ({
		browser,
	}) => {
		test.setTimeout(420000);
		const page = await (await browser.newContext()).newPage();
		recoveredPage = page;

		const newPassword = `${user.password}-Recovered1!`;
		const since = mailOutboxNow();

		await page.goto("/recover");

		// Step 1 - email. Every step renders exactly one form with one submit.
		const submit = page.locator('form button[type="submit"]');
		await expect(page.locator("#email")).toBeVisible({
			timeout: COLD_START_MS,
		});
		await page.locator("#email").fill(user.email);
		await submit.click();

		// Step 2 - the emailed recovery code.
		const codeInput = page.locator("#code");
		await expect(codeInput).toBeVisible({ timeout: COLD_START_MS });
		const code = await waitForCode({
			purpose: "recovery",
			email: user.email,
			since,
		});
		await codeInput.fill(code === "000000" ? "111111" : "000000");
		await submit.click();
		await expect(
			page.getByText(uiText("auth_recover_toast_code_invalid_or_expired")),
		).toBeVisible();
		await codeInput.fill(code);
		await submit.click();

		// Step 3 - a Recovery Key of somebody else first, then the right one.
		const recoveryKeyInput = page.locator("#recoveryKey");
		await expect(recoveryKeyInput).toBeVisible({ timeout: COLD_START_MS });
		// A typing error shows here already, not after the new password.
		await recoveryKeyInput.fill(recoveryKey.slice(0, -1));
		await submit.click();
		await expect(
			page.getByText(uiText("auth_recover_toast_recovery_key_invalid")),
		).toBeVisible();
		await recoveryKeyInput.fill(
			"R1-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2-BCDEF-GHIJK",
		);
		await submit.click();
		await page.locator("#newPassword").fill(newPassword);
		await page.locator("#confirmPassword").fill(newPassword);
		await submit.click();
		await expect(
			page.getByText(uiText("auth_recover_toast_recovery_key_rejected")),
		).toBeVisible({ timeout: KEY_WORK_MS });
		await recoveryKeyInput.fill(recoveryKey);
		await submit.click();

		// Step 4 - the new master password.
		await expect(page.locator("#newPassword")).toBeVisible();
		await page.locator("#newPassword").fill(newPassword);
		await page.locator("#confirmPassword").fill(newPassword);
		await submit.click();

		// Step 5 - the new Secret Key. Resetting the password mints a fresh one, so
		// the Emergency Kit from signup is now stale.
		await expect(page.locator("#newPassword")).toHaveCount(0, {
			timeout: 240000,
		});
		const newSecretKey = (
			await page.getByText(/^A3-[A-Z2-7-]+$/).innerText()
		).trim();
		expect(newSecretKey).not.toBe(user.secretKey);

		// The kit gate again: no way past this screen without saving the new key.
		const continueToVault = page.getByRole("button", {
			name: uiText("auth_recover_button_continue_to_vault"),
		});
		await expect(continueToVault).toBeDisabled();
		const [download] = await Promise.all([
			page.waitForEvent("download"),
			page
				.getByRole("button", {
					name: uiText("auth_recover_button_download_kit"),
				})
				.click(),
		]);
		expect(download.suggestedFilename()).toMatch(
			/^bittery-emergency-kit\.(pdf|txt)$/,
		);
		await expect(continueToVault).toBeEnabled();

		recoveredUser = {
			...user,
			password: newPassword,
			secretKey: newSecretKey,
		};
	});

	test("the recovered credentials sign in on a clean device and the vault is still readable", async ({
		page,
	}) => {
		test.setTimeout(KEY_WORK_MS + COLD_START_MS);

		await signIn(page, recoveredUser);

		// Recovery re-wrapped the vault keys under the new master unlock key; if it
		// had not, the personal vault would be unreadable here.
		await gotoRoute(
			page,
			"/vaults",
			page.getByTestId("vault-nav-link").first(),
		);
		expect(await vaultsOpenedByTypeScript(page, recoveredUser)).toBe(1);
	});

	test("the previous password no longer signs in", async ({ page }) => {
		await page.goto("/login");
		await page.locator("#email").fill(user.email);
		await page.locator("#secretKey").fill(user.secretKey);
		await page.locator("#password").fill(user.password);
		await page.getByTestId("signin-submit-button").click();
		await expect(
			page
				.locator("[data-sonner-toast]")
				.filter({ has: page.locator(".text-destructive") }),
		).toBeVisible({ timeout: KEY_WORK_MS });
		await expect(page).toHaveURL(/\/login/);
	});

	// Last, because a failure here skips every test after it.
	test("recovering ends in an unlocked Account", async () => {
		await recoveredPage
			.getByRole("button", {
				name: uiText("auth_recover_button_continue_to_vault"),
			})
			.click();
		await expect(appShell(recoveredPage)).toBeVisible();
	});
});

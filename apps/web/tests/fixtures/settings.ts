/** Changing the address of an Account on `/settings`. */
import { expect, type Locator, type Page } from "@playwright/test";
import type { TestUser } from "./auth";
import { mailOutboxNow, waitForCode, waitForMail } from "./mail-outbox";
import { uiText } from "./messages";
import { toastWithText, VAULT_READY_TIMEOUT_MS } from "./vault";

/** Fills in the change and waits until the code is asked for. Answers the dialog and the code. */
export async function requestEmailChange(
	page: Page,
	user: TestUser,
	newEmail: string,
): Promise<{ dialog: Locator; code: string }> {
	await page.getByTestId("settings-tab-account").click();
	await page
		.getByRole("button", {
			name: uiText("settings_change_email_dialog_trigger"),
		})
		.click();
	const dialog = page.getByRole("dialog", {
		name: uiText("settings_change_email_dialog_title"),
	});
	await expect(dialog.locator("#currentEmail")).toHaveValue(user.email);
	await dialog.locator("#newEmail").fill(newEmail);
	await dialog.locator("#confirmEmail").fill(newEmail);
	await dialog.locator("#emailChangePassword").fill(user.password);
	const since = mailOutboxNow();
	await submitEmailChange(dialog);
	await expect(dialog.locator("#emailChangeCode")).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	const code = await waitForCode({
		purpose: "email_change",
		email: newEmail,
		since,
	});
	return { dialog, code };
}

/** Sends the code. The old address then gets a notice, and a new Recovery Key is offered. */
export async function confirmEmailChange(
	page: Page,
	user: TestUser,
	dialog: Locator,
	code: string,
): Promise<void> {
	const since = mailOutboxNow();
	await dialog.locator("#emailChangeCode").fill(code);
	await submitEmailChange(dialog);
	await expect(
		toastWithText(page, uiText("settings_change_email_dialog_toast_updated")),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await waitForMail({
		purpose: "email_changed_notice",
		email: user.email,
		since,
	});
}

export async function submitEmailChange(dialog: Locator): Promise<void> {
	await dialog
		.getByRole("button", {
			name: uiText("settings_change_email_dialog_action_submit"),
		})
		.click();
}

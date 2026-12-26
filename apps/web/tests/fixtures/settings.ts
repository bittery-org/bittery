/** Changing the address of an Account, and a new Emergency Kit, on `/settings`. */
import { expect, type Locator, type Page } from "@playwright/test";
import { type EmergencyKit, saveEmergencyKit, type TestUser } from "./auth";
import { mailOutboxNow, waitForCode, waitForMail } from "./mail-outbox";
import { uiText } from "./messages";
import { openSetting, toastWithText, VAULT_READY_TIMEOUT_MS } from "./vault";

/** Fills in the change and waits until the code is asked for. Answers the card and the code. */
export async function requestEmailChange(
	page: Page,
	user: TestUser,
	newEmail: string,
): Promise<{ card: Locator; code: string }> {
	const card = await openSetting(page, "person");
	await expect(card.locator("#setting-email")).toHaveValue(user.email);
	await card.locator("#setting-email").fill(newEmail);
	await card.locator("#setting-password").fill(user.password);
	const since = mailOutboxNow();
	await card.getByRole("button", { name: uiText("save") }).click();
	await expect(card.getByTestId("code-input")).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	const code = await waitForCode({
		purpose: "email_change",
		email: newEmail,
		since,
	});
	return { card, code };
}

export async function enterEmailCode(
	page: Page,
	card: Locator,
	code: string,
): Promise<void> {
	const digits = card.getByTestId("code-input").locator("input");
	await digits.first().click();
	for (const digit of code) await page.keyboard.press(digit);
	await card.getByRole("button", { name: uiText("email_change") }).click();
}

/** Sends the code. The old address then gets a notice, and the new Emergency Kit is there. */
export async function confirmEmailChange(
	page: Page,
	user: TestUser,
	newEmail: string,
	{ card, code }: { card: Locator; code: string },
): Promise<void> {
	const since = mailOutboxNow();
	await enterEmailCode(page, card, code);
	await expect(
		toastWithText(page, uiText("email_changed", { email: newEmail })),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect(page.getByTestId("new-kit")).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await waitForMail({
		purpose: "email_changed_notice",
		email: user.email,
		since,
	});
}

/** Saves the new sheet that is shown, and looks at it once. After that its Recovery Key counts. */
export async function takeNewKit(page: Page): Promise<EmergencyKit> {
	const kit = await saveEmergencyKit(page);
	const check = page.getByTestId("kit-check-form");
	await expect(check).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await check.locator("#last-characters").fill(kit.secretKey.slice(-5));
	await check.getByRole("button", { name: uiText("kit_check") }).click();
	await expect(toastWithText(page, uiText("kit_check_done"))).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(page.getByTestId("setting-kit")).toContainText(
		uiText("kit_checked_today"),
		{ timeout: VAULT_READY_TIMEOUT_MS },
	);
	return kit;
}

import type { Page } from "@playwright/test";
import {
	expect,
	generateTestUser,
	signIn,
	signUp,
	test,
} from "../fixtures/auth";
import { uiText } from "../fixtures/messages";
import {
	createItem,
	createVault,
	itemRow,
	openItem,
	openVault,
	toastWithText,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

async function rename(page: Page, from: string, to: string): Promise<void> {
	await openItem(page, from);
	await page.getByTestId("item-edit-button").click();
	const sheet = page.getByTestId("edit-item-dialog");
	await sheet.locator("#title").fill(to);
	await sheet.getByTestId("item-form-submit-button").click();
	await expect(sheet).toBeHidden();
	await expect(itemRow(page, to)).toBeVisible();
}

/** One person with two devices. Both change the same Item while the first one is offline. */
test("a change that another device was faster with is shown, and can be saved or discarded", async ({
	page,
	context,
	browser,
}) => {
	test.setTimeout(240000);
	const user = await signUp(page, generateTestUser());
	const vaultName = "Two devices";
	const vaultId = await createVault(page, vaultName);
	await createItem(page, "login", (sheet) =>
		sheet.locator("#title").fill("Bank"),
	);
	const notice = page.getByTestId("unsaved-changes-notice");
	const otherContext = await browser.newContext();
	try {
		const other = await otherContext.newPage();
		await signIn(other, user);
		await openVault(other, vaultId);
		const meet = async (item: string, mine: string, theirs: string) => {
			await expect(itemRow(page, item)).toBeVisible({
				timeout: VAULT_READY_TIMEOUT_MS,
			});
			await expect(
				itemRow(page, item).getByTestId("item-status-pending"),
			).toHaveCount(0);
			await context.setOffline(true);
			await rename(page, item, mine);
			await rename(other, item, theirs);
			await expect(other.getByTestId("item-detail-status-pending")).toHaveCount(
				0,
			);
			await context.setOffline(false);
			await expect(
				itemRow(page, mine).getByTestId("item-status-unsaved"),
			).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
			await expect(itemRow(page, theirs)).toBeVisible();
			await expect(notice).toContainText(uiText("unsaved_notice"));
		};

		await meet("Bank", "Mine", "Theirs");
		await openItem(page, "Mine");
		const bar = page.getByTestId("item-detail-status-unsaved");
		await expect(bar).toContainText(uiText("unsaved_reason_changed"));
		await expect(page.getByTestId("item-edit-button")).toHaveCount(0);
		await bar
			.getByRole("button", { name: uiText("unsaved_action_save") })
			.click();
		await page.getByRole("menuitem", { name: vaultName }).click();
		await expect(
			toastWithText(page, uiText("unsaved_toast_saved")),
		).toBeVisible();
		await expect(notice).toBeEmpty();
		await expect(page.getByTestId("item-status-unsaved")).toHaveCount(0);
		// The other device has both now.
		await expect(itemRow(other, "Mine")).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await expect(itemRow(other, "Theirs")).toBeVisible();

		await meet("Theirs", "Mine again", "Theirs again");
		await notice
			.getByRole("button", { name: uiText("unsaved_notice_action") })
			.click();
		const change = page.getByTestId("unsaved-change");
		await expect(change).toContainText("Mine again");
		await change
			.getByRole("button", { name: uiText("unsaved_action_discard") })
			.click();
		await page
			.getByTestId("unsaved-discard-dialog")
			.getByRole("button", { name: uiText("unsaved_action_discard") })
			.click();
		await expect(itemRow(page, "Mine again")).toHaveCount(0);
		await expect(notice).toBeEmpty();
		await expect(itemRow(page, "Theirs again")).toBeVisible();
	} finally {
		await otherContext.close();
	}
});

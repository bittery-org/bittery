import type { Page } from "@playwright/test";
import {
	expect,
	generateTestUser,
	signIn,
	signUp,
	test,
} from "../fixtures/auth";
import { uiText } from "../fixtures/messages";
import { createShareLink } from "../fixtures/sharing";
import {
	closeItem,
	createItem,
	createVault,
	expectAllSent,
	itemRow,
	openItem,
	openVault,
	renameItem,
	toastWithText,
	trashItem,
	VAULT_READY_TIMEOUT_MS,
	vaultNavLink,
} from "../fixtures/vault";

/** One person with two devices. Both change the same Item while the first one is offline. */
/** What Core has, whether a page shows it or not. */
const titlesInCore = (page: Page): Promise<string[]> =>
	page.evaluate(async (module) => {
		const { runtimeClient } = await import(module);
		const items = runtimeClient.items(runtimeClient.resolveAccount());
		return items
			.getSnapshot()
			.value.items.map(
				(item: { data: { data: { title: string } } }) => item.data.data.title,
			);
	}, "/src/lib/runtime.ts");

const titlesInTrash = (page: Page): Promise<string[]> =>
	page.evaluate(async (module) => {
		const { runtimeClient } = await import(module);
		const items = runtimeClient.items(runtimeClient.resolveAccount());
		return items
			.getSnapshot()
			.value.items.filter((item: { deletedAt?: string }) => item.deletedAt)
			.map(
				(item: { data: { data: { title: string } } }) => item.data.data.title,
			);
	}, "/src/lib/runtime.ts");

test("a change that another device was faster with is a question, and one of the two counts", async ({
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
			await expectAllSent(page);
			await context.setOffline(true);
			await renameItem(page, item, mine);
			await renameItem(other, item, theirs);
			await expect(other.getByTestId("item-detail-status-pending")).toHaveCount(
				0,
			);
			await context.setOffline(false);
			await expect(notice).toContainText(uiText("unsaved_notice"), {
				timeout: VAULT_READY_TIMEOUT_MS,
			});
			// The open Item asks. The mark is for the row.
			await closeItem(page);
			await expect(page.getByTestId("item-status-unsaved")).toBeVisible();
			// Until somebody has answered, the list shows what the Server has.
			await expect(itemRow(page, theirs)).toBeVisible();
			await expect(itemRow(page, mine)).toHaveCount(0);
		};

		await meet("Bank", "Mine", "Theirs");
		await openItem(page, "Theirs");
		const question = page.getByTestId("version-question");
		await expect(question).toContainText(uiText("version_several_device"));
		await question.getByTestId("version-take-own").click();
		await expect(toastWithText(page, uiText("version_chosen"))).toBeVisible();
		await expect(question).toHaveCount(0);
		await expect(notice).toBeEmpty();
		await expect(page.getByTestId("item-status-unsaved")).toHaveCount(0);
		// The other device has the one that counts.
		await expect(itemRow(other, "Mine")).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await expect(itemRow(other, "Theirs")).toHaveCount(0);

		await meet("Mine", "Mine again", "Theirs again");
		await notice
			.getByRole("button", { name: uiText("unsaved_notice_action") })
			.click();
		const change = page.getByTestId("unsaved-change");
		await expect(change).toContainText("Mine again");
		await change
			.getByRole("button", { name: uiText("version_keep_theirs") })
			.click();
		await expect(change).toHaveCount(0);
		await page.keyboard.press("Escape");
		await expect(itemRow(page, "Mine again")).toHaveCount(0);
		await expect(notice).toBeEmpty();
		await expect(itemRow(page, "Theirs again")).toBeVisible();

		// The form is open while the other device saves. Nothing is overwritten, and nothing is lost.
		await openItem(page, "Theirs again");
		await page.getByTestId("item-edit-button").click();
		const form = page.getByTestId("edit-item-form");
		await form.locator("#title").fill("Typed meanwhile");
		await renameItem(other, "Theirs again", "Theirs at last");
		// The list leaves the Item in the form as it was. This Device has the other title already.
		await expect
			.poll(() => titlesInCore(page), { timeout: VAULT_READY_TIMEOUT_MS })
			.toContain("Theirs at last");
		await form.getByTestId("item-form-submit-button").click();
		await expect(form).toBeHidden();
		await expect(notice).toContainText(uiText("unsaved_notice"));
		await closeItem(page);
		await expect(itemRow(page, "Theirs at last")).toBeVisible();
		await expect(itemRow(page, "Typed meanwhile")).toHaveCount(0);
		await expect(page.getByTestId("item-status-unsaved")).toBeVisible();
	} finally {
		await otherContext.close();
	}
});

test("a form and a new link stay on the page when the other device takes their Item away", async ({
	page,
	browser,
}) => {
	test.setTimeout(240000);
	const user = await signUp(page, generateTestUser());
	const homeId = await createVault(page, "Stays here");
	const goneId = await createVault(page, "Goes away");
	const add = (title: string) =>
		createItem(page, "login", (sheet) => sheet.locator("#title").fill(title));
	for (const title of ["Shared", "Deleted", "Taken away"]) await add(title);
	await expectAllSent(page);
	const notice = page.getByTestId("unsaved-changes-notice");
	const otherContext = await browser.newContext();
	try {
		const other = await otherContext.newPage();
		await signIn(other, user);
		await openVault(other, goneId);
		const trashThere = async (title: string) => {
			await openItem(other, title);
			await trashItem(other, title);
			await expect
				.poll(() => titlesInTrash(page), { timeout: VAULT_READY_TIMEOUT_MS })
				.toContain(title);
		};

		await openItem(page, "Shared");
		const url = await createShareLink(page, { copyBeforeClose: false });
		await trashThere("Shared");
		await expect(page.getByTestId("share-link-value")).toHaveText(url);
		await page.getByTestId("share-done-button").click();
		await page
			.getByTestId("loss-question")
			.getByRole("button", { name: uiText("share_leave") })
			.click();
		await expect(itemRow(page, "Shared")).toHaveCount(0);

		const form = page.getByTestId("edit-item-form");
		const type = async (item: string, title: string) => {
			await openItem(page, item);
			await page.getByTestId("item-edit-button").click();
			await form.locator("#title").fill(title);
		};
		const saveAsNew = async (title: string) => {
			await expect(form.locator("#title")).toHaveValue(title);
			await form.getByTestId("item-form-submit-button").click();
			await expect(form).toBeHidden();
			await expect(notice).toContainText(uiText("unsaved_notice"));
			await notice
				.getByRole("button", { name: uiText("unsaved_notice_action") })
				.click();
			const change = page.getByTestId("unsaved-change");
			await expect(change).toContainText(title);
			await change
				.getByRole("button", { name: uiText("unsaved_action_save") })
				.click();
			await page.getByRole("menuitem", { name: "Stays here" }).click();
			await expect(change).toHaveCount(0);
			await page.keyboard.press("Escape");
			await expect(notice).toBeEmpty();
		};

		await type("Deleted", "Typed before it was deleted");
		await trashThere("Deleted");
		await saveAsNew("Typed before it was deleted");

		await openVault(page, goneId);
		await type("Taken away", "Typed before it was taken away");
		await other.getByTestId("vault-menu-button").click();
		await other.getByTestId("delete-vault-button").click();
		await other.getByTestId("delete-vault-confirm").click();
		await expect(vaultNavLink(page, goneId)).toHaveCount(0, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await saveAsNew("Typed before it was taken away");

		await openVault(page, homeId);
		for (const title of [
			"Typed before it was deleted",
			"Typed before it was taken away",
		])
			await expect(itemRow(page, title)).toBeVisible();
	} finally {
		await otherContext.close();
	}
});

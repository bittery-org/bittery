import { readFile } from "node:fs/promises";
import { nanoid } from "nanoid";
import { expect, generateTestUser, signUp, test } from "../fixtures/auth";
import { uiText } from "../fixtures/messages";
import {
	attachFile,
	createItem,
	createVault,
	fileButton,
	openAllItems,
	openFiles,
	openItem,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

test("foreground Attachment upload, download, rename and delete use the live Runtime projection", async ({
	page,
}) => {
	test.setTimeout(240000);
	const user = generateTestUser();
	await signUp(page, user);
	const title = `Attachment Item ${nanoid(6)}`;
	await createVault(page, `Attachment Vault ${nanoid(6)}`);
	await createItem(page, "login", async (sheet) => {
		await sheet.locator("#title").fill(title);
	});
	await openItem(page, title);
	const bytes = Buffer.from(
		"Runtime attachment plaintext — retained exactly\n",
	);
	const attachmentId = await attachFile(page, "original.txt", bytes);
	await expect(fileButton(page, "original.txt")).toBeVisible();

	let dialog = await openFiles(page);
	const row = page.locator(
		`[data-testid="attachment-row"][data-attachment-id="${attachmentId}"]`,
	);
	const downloading = page.waitForEvent("download");
	await row
		.getByRole("button", {
			name: uiText("vaults_detail_items_attachments_action_download"),
		})
		.click();
	const download = await downloading;
	expect(download.suggestedFilename()).toBe("original.txt");
	const path = await download.path();
	if (!path) throw new Error("Attachment download did not produce a file");
	expect(await readFile(path)).toEqual(bytes);
	await row
		.getByRole("button", {
			name: uiText("vaults_detail_items_attachments_action_rename_attachment"),
		})
		.click();
	await row.locator("input").fill("renamed.txt");
	await row.locator("input").press("Enter");
	await expect(dialog.getByText("renamed.txt", { exact: true })).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await page.keyboard.press("Escape");
	await expect(dialog).toBeHidden();
	await openAllItems(page);
	await openItem(page, title);
	await expect(fileButton(page, "renamed.txt")).toBeVisible();
	await expect(fileButton(page, "original.txt")).toHaveCount(0);
	dialog = await openFiles(page);

	await row
		.getByRole("button", {
			name: uiText("vaults_detail_items_attachments_action_delete_attachment"),
		})
		.click();
	await expect(row).toHaveCount(0);
	await page.keyboard.press("Escape");
	await expect(dialog).toBeHidden();
	await openAllItems(page);
	await openItem(page, title);
	await expect(fileButton(page, "renamed.txt")).toHaveCount(0);
});

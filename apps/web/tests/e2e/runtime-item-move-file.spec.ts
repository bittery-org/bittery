import { readFile } from "node:fs/promises";
import { nanoid } from "nanoid";
import { expect, generateTestUser, signUp, test } from "../fixtures/auth";
import { activateTeamPlan } from "../fixtures/billing";
import { runE2eSql, sqlString } from "../fixtures/e2e-database";
import { uiText } from "../fixtures/messages";
import {
	appShell,
	createItem,
	createVault,
	itemRow,
	openItem,
	openItemMenu,
	reloadRoute,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

test("an Item with a file moves offline and the file opens in its new Vault", async ({
	page,
	context,
}) => {
	test.setTimeout(240_000);
	const user = generateTestUser();
	// The app keeps the plan's limits it read once. A new document reads them again.
	await signUp(page, user);
	activateTeamPlan(user.email);
	await reloadRoute(page, "/home", user.password, appShell(page));
	const title = `Item with file ${nanoid(6)}`;
	const targetName = `Move target ${nanoid(6)}`;
	const targetVaultId = await createVault(page, targetName);
	await createVault(page, `Move source ${nanoid(6)}`);
	await createItem(page, "login", async (sheet) => {
		await sheet.locator("#title").fill(title);
	});
	await openItem(page, title);
	const pane = page.getByTestId("item-detail-pane");
	const bytes = Buffer.from("The file keeps every byte\n");
	const choosingFile = page.waitForEvent("filechooser");
	await pane
		.getByRole("button", {
			name: uiText("vaults_detail_items_attachments_action_attach_file"),
			exact: true,
		})
		.click();
	await (await choosingFile).setFiles({
		name: "statement.txt",
		mimeType: "text/plain",
		buffer: bytes,
	});
	await pane
		.getByRole("button", {
			name: uiText("vaults_detail_items_attachments_action_upload"),
			exact: true,
		})
		.click();
	const row = pane
		.getByTestId("attachment-row")
		.filter({ has: page.getByText("statement.txt", { exact: true }) });
	await expect(row).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	const attachmentId = await row.getAttribute("data-attachment-id");
	if (!attachmentId) throw new Error("The uploaded file has no identity");
	const stored = () =>
		runE2eSql(
			`SELECT vault_id || ' ' || storage_key FROM item_attachment WHERE id = '${sqlString(attachmentId)}';`,
		);
	const before = stored();

	const uploads: string[] = [];
	page.on("request", (request) => {
		if (request.method() === "PUT" && new URL(request.url()).port === "3030")
			uploads.push(request.url());
	});
	await context.setOffline(true);
	await openItemMenu(page);
	await page.getByTestId("item-move-button").click();
	const moveDialog = page.getByRole("dialog", {
		name: uiText("vaults_detail_items_move_dialog_title", { title }),
	});
	await moveDialog.getByRole("option", { name: targetName }).click();
	await moveDialog
		.getByRole("button", {
			name: uiText("vaults_detail_items_move_dialog_action_move"),
			exact: true,
		})
		.click();
	await page.waitForURL(`**/vaults/${targetVaultId}**`);
	await expect(itemRow(page, title)).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	expect(stored()).toBe(before);

	await context.setOffline(false);
	await expect
		.poll(stored, { timeout: VAULT_READY_TIMEOUT_MS })
		.toContain(targetVaultId);
	// The row names its new Vault and still the same stored object.
	const objectOf = (output: string) => output.match(/attachments\/\S+/)?.[0];
	expect(objectOf(stored())).toBe(objectOf(before));
	expect(objectOf(before)).toBeDefined();
	expect(uploads).toEqual([]);

	await openItem(page, title);
	await expect(row).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	const downloading = page.waitForEvent("download");
	await row
		.getByRole("button", {
			name: uiText("vaults_detail_items_attachments_action_download"),
		})
		.click();
	const download = await downloading;
	expect(download.suggestedFilename()).toBe("statement.txt");
	const path = await download.path();
	if (!path) throw new Error("The download did not produce a file");
	expect(await readFile(path)).toEqual(bytes);
});

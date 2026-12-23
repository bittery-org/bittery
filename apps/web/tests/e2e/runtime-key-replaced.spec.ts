import { nanoid } from "nanoid";
import {
	expect,
	generateTestUser,
	signIn,
	signUp,
	test,
} from "../fixtures/auth";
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
	openVault,
	reloadRoute,
	toastWithText,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

/**
 * One person with two devices. The first one is offline while the second one gives the Vault a new
 * key. What the first one accepted in the meantime is sealed under the old key, which the Server
 * refuses, so it has to be sealed again to arrive.
 */
test("work accepted offline arrives after another device replaced the key of its Vault", async ({
	page,
	context,
	browser,
}) => {
	test.setTimeout(300000);
	const person = generateTestUser();
	const user = await signUp(page, person);
	activateTeamPlan(person.email);
	// The app keeps the plan's limits it read once. A new document reads them again.
	await reloadRoute(page, "/home", user.password, appShell(page));
	const sourceId = await createVault(page, `Source ${nanoid(6)}`);
	const moved = `Moved ${nanoid(6)}`;
	await createItem(page, "login", async (sheet) => {
		await sheet.locator("#title").fill(moved);
	});
	const pane = page.getByTestId("item-detail-pane");
	const choosing = page.waitForEvent("filechooser");
	await pane
		.getByRole("button", {
			name: uiText("vaults_detail_items_attachments_action_attach_file"),
			exact: true,
		})
		.click();
	await (await choosing).setFiles({
		name: "statement.txt",
		mimeType: "text/plain",
		buffer: Buffer.from("what the file says"),
	});
	await pane
		.getByRole("button", {
			name: uiText("vaults_detail_items_attachments_action_upload"),
		})
		.click();
	await expect(
		toastWithText(
			page,
			uiText("vaults_detail_items_attachments_toast_uploaded"),
		),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });

	const vaultName = `Target ${nanoid(6)}`;
	const vaultId = await createVault(page, vaultName);
	const keyVersion = () =>
		runE2eSql(
			`SELECT 'version ' || key_version FROM vault WHERE id = '${sqlString(vaultId)}';`,
		);
	const askForNewKey = () =>
		runE2eSql(
			`UPDATE vault SET key_rotation_due = true WHERE id = '${sqlString(vaultId)}';`,
		);
	// The mark above sends no Sync event, so only a device that signs in after it knows that the key
	// is due.
	const other = await browser.newContext();
	const third = await browser.newContext();
	try {
		askForNewKey();
		const otherPage = await other.newPage();
		await signIn(otherPage, user);
		await openVault(otherPage, vaultId);

		await context.setOffline(true);
		const created = `Offline ${nanoid(6)}`;
		await createItem(page, "login", async (sheet) => {
			await sheet.locator("#title").fill(created);
			await sheet.locator("#username").fill("written-offline");
		});
		await openVault(page, sourceId);
		await openItem(page, moved);
		await openItemMenu(page);
		await page.getByTestId("item-move-button").click();
		const dialog = page.getByRole("dialog", {
			name: uiText("vaults_detail_items_move_dialog_title", { title: moved }),
		});
		await dialog.getByRole("option", { name: vaultName }).click();
		await dialog
			.getByRole("button", {
				name: uiText("vaults_detail_items_move_dialog_action_move"),
				exact: true,
			})
			.click();
		await page.waitForURL(`**/vaults/${vaultId}**`);

		const replaceKey = async (device: typeof page) => {
			await device
				.getByTestId("vault-key-notice")
				.getByRole("button", {
					name: uiText("vault_key_notice_action_replace"),
				})
				.click({ timeout: VAULT_READY_TIMEOUT_MS });
			await expect(
				toastWithText(device, uiText("vault_key_notice_toast_replaced")),
			).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		};
		await replaceKey(otherPage);
		expect(keyVersion()).toContain("version 2");
		await context.setOffline(false);

		// The other device reads both with the new key alone.
		for (const title of [created, moved]) {
			await expect(itemRow(otherPage, title)).toBeVisible({
				timeout: VAULT_READY_TIMEOUT_MS,
			});
			await expect(itemRow(page, title)).toBeVisible();
		}
		await openItem(otherPage, created);
		await expect(
			otherPage.getByTestId("item-detail-pane").getByText("written-offline"),
		).toBeVisible();

		// The file is still encrypted for the Vault of its upload, and a second new key rewraps only
		// its key.
		const expectFile = async (device: typeof page) => {
			await openItem(device, moved);
			const downloading = device.waitForEvent("download");
			await device
				.getByTestId("item-detail-pane")
				.getByRole("button", {
					name: uiText("vaults_detail_items_attachments_action_download"),
				})
				.click({ timeout: VAULT_READY_TIMEOUT_MS });
			const stream = await (await downloading).createReadStream();
			const chunks: Buffer[] = [];
			for await (const chunk of stream) chunks.push(Buffer.from(chunk));
			expect(Buffer.concat(chunks).toString()).toBe("what the file says");
		};
		await expectFile(otherPage);
		askForNewKey();
		const thirdPage = await third.newPage();
		await signIn(thirdPage, user);
		await openVault(thirdPage, vaultId);
		await replaceKey(thirdPage);
		expect(keyVersion()).toContain("version 3");
		await expectFile(thirdPage);
		await expectFile(page);
	} finally {
		await other.close();
		await third.close();
	}
});

import { nanoid } from "nanoid";
import {
	expect,
	generateTestUser,
	signIn,
	signUp,
	test,
} from "../fixtures/auth";
import { runE2eSql, sqlString } from "../fixtures/e2e-database";
import { uiText } from "../fixtures/messages";
import {
	attachFile,
	createItem,
	createVault,
	fileButton,
	itemCard,
	itemRow,
	moveItem,
	openItem,
	openVault,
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
	const sourceId = await createVault(page, `Source ${nanoid(6)}`);
	const moved = `Moved ${nanoid(6)}`;
	await createItem(page, "login", async (sheet) => {
		await sheet.locator("#title").fill(moved);
	});
	await attachFile(page, "statement.txt", Buffer.from("what the file says"));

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
		await moveItem(page, moved, { id: vaultId, name: vaultName });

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
			itemCard(otherPage).getByText("written-offline"),
		).toBeVisible();

		// The file is still encrypted for the Vault of its upload, and a second new key rewraps only
		// its key.
		const expectFile = async (device: typeof page) => {
			await openItem(device, moved);
			const downloading = device.waitForEvent("download");
			await fileButton(device, "statement.txt").click({
				timeout: VAULT_READY_TIMEOUT_MS,
			});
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

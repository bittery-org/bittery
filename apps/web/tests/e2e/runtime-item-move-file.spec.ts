import { readFile } from "node:fs/promises";
import { nanoid } from "nanoid";
import { expect, generateTestUser, signUp, test } from "../fixtures/auth";
import { runE2eSql, sqlString } from "../fixtures/e2e-database";
import {
	attachFile,
	createItem,
	createVault,
	fileButton,
	moveItem,
	openItem,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

test("an Item with a file moves offline and the file opens in its new Vault", async ({
	page,
	context,
}) => {
	test.setTimeout(240_000);
	const user = generateTestUser();
	await signUp(page, user);
	const title = `Item with file ${nanoid(6)}`;
	const targetName = `Move target ${nanoid(6)}`;
	const targetVaultId = await createVault(page, targetName);
	await createVault(page, `Move source ${nanoid(6)}`);
	await createItem(page, "login", async (sheet) => {
		await sheet.locator("#title").fill(title);
	});
	await openItem(page, title);
	const bytes = Buffer.from("The file keeps every byte\n");
	const attachmentId = await attachFile(page, "statement.txt", bytes);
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
	await moveItem(page, title, { id: targetVaultId, name: targetName });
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
	const downloading = page.waitForEvent("download");
	await fileButton(page, "statement.txt").click();
	const download = await downloading;
	expect(download.suggestedFilename()).toBe("statement.txt");
	const path = await download.path();
	if (!path) throw new Error("The download did not produce a file");
	expect(await readFile(path)).toEqual(bytes);
});

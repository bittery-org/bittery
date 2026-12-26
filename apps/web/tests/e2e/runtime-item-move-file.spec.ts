import { readFile } from "node:fs/promises";
import { nanoid } from "nanoid";
import { expect, generateTestUser, signUp, test } from "../fixtures/auth";
import { runE2eSql, sqlString } from "../fixtures/e2e-database";
import { uiText } from "../fixtures/messages";
import {
	addLine,
	attachFile,
	createItem,
	createVault,
	editItem,
	fileButton,
	itemRow,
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

test("an edit that also chooses another Vault is one change, and its new file follows", async ({
	page,
}) => {
	test.setTimeout(240_000);
	await signUp(page, generateTestUser());
	const title = `Item ${nanoid(6)}`;
	const targetName = `Edit target ${nanoid(6)}`;
	const targetVaultId = await createVault(page, targetName);
	await createVault(page, `Edit source ${nanoid(6)}`);
	const itemId = await createItem(page, "login", async (sheet) => {
		await sheet.locator("#title").fill(title);
	});
	await openItem(page, title);
	const changes: string[] = [];
	page.on("request", (request) => {
		const { pathname } = new URL(request.url());
		if (request.method() !== "GET" && pathname.includes(`/items/${itemId}`))
			changes.push(`${request.method()} ${pathname}`);
	});

	const renamed = `${title}, mine`;
	await editItem(page, async (form) => {
		await form.locator("#title").fill(renamed);
		await form.getByTestId("vault-field").click();
		await page.getByRole("option", { name: targetName }).click();
		const choosing = page.waitForEvent("filechooser");
		await addLine(page, uiText("item_value_file"));
		await (await choosing).setFiles({
			name: "mine.txt",
			mimeType: "text/plain",
			buffer: Buffer.from("only there\n"),
		});
		await expect(
			form.getByTestId("file-line").getByText("mine.txt"),
		).toBeVisible();
	});

	await page.waitForURL(`**/vaults/${targetVaultId}**`);
	await expect(itemRow(page, renamed)).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	expect(changes[0]).toBe(`POST /api/v1/items/${itemId}/moves`);
	expect(changes.filter((change) => change.startsWith("PATCH"))).toEqual([]);
	const files = runE2eSql(
		`SELECT vault_id FROM item_attachment WHERE item_id = '${sqlString(itemId)}';`,
	);
	expect(files).toContain(targetVaultId);
});

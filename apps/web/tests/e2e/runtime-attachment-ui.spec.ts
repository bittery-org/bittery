import { readFile } from "node:fs/promises";
import { nanoid } from "nanoid";
import { expect, generateTestUser, signUp, test } from "../fixtures/auth";
import { uiText } from "../fixtures/messages";
import {
	attachFile,
	createItem,
	createVault,
	editItem,
	fileButton,
	itemCard,
	openAllItems,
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

	const downloading = page.waitForEvent("download");
	await fileButton(page, "original.txt").click();
	const download = await downloading;
	expect(download.suggestedFilename()).toBe("original.txt");
	const path = await download.path();
	if (!path) throw new Error("Attachment download did not produce a file");
	expect(await readFile(path)).toEqual(bytes);

	// The Item changes along with its file, in one go.
	await editItem(page, async (form) => {
		await form.locator("#username").fill("lena");
		await form
			.getByRole("button", {
				name: uiText("form_file_rename", { name: "original.txt" }),
			})
			.click();
		const name = form.getByRole("textbox", { name: uiText("form_file_name") });
		await name.fill("renamed.txt");
		await name.press("Enter");
	});
	await expect(fileButton(page, "renamed.txt")).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(itemCard(page)).toContainText("lena");
	await openAllItems(page);
	await openItem(page, title);
	await expect(
		page.locator(
			`[data-testid="card-file"][data-attachment-id="${attachmentId}"]`,
		),
	).toContainText("renamed.txt");
	await expect(fileButton(page, "original.txt")).toHaveCount(0);

	// What goes only goes when the form is saved.
	await editItem(page, async (form) => {
		const remove = form.getByRole("button", {
			name: uiText("form_remove", { name: "renamed.txt" }),
		});
		await remove.click();
		await form.getByRole("button", { name: uiText("form_bring_back") }).click();
		await remove.click();
		await expect(form.getByTestId("file-line")).toContainText(
			uiText("form_goes_when_saved"),
		);
	});
	await openAllItems(page);
	await openItem(page, title);
	await expect(fileButton(page, "renamed.txt")).toHaveCount(0);
});

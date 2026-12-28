import JSZip from "jszip";
import { nanoid } from "nanoid";
import {
	expect,
	generateTestCreditCard,
	generateTestLoginItem,
	generateTestSecureNote,
	generateTestUser,
	signIn,
	signUp,
	type TestUser,
	test,
} from "../fixtures/auth";
import { uiText } from "../fixtures/messages";
import {
	addLine,
	closeItem,
	createItem,
	createVault,
	detailRow,
	editItem,
	fileButton,
	itemCard,
	itemRow,
	openItem,
	openItemId,
	openNewItem,
	openSetting,
	openSettings,
	reloadRoute,
	revealValue,
	toastWithText,
	trashItem,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

/**
 * Item CRUD across all five categories, plus the per-item affordances that hang
 * off the open card: custom fields, earlier passwords, star, copy and reveal.
 *
 * One signup for the whole file, on a throwaway context - PBKDF2 at 600k
 * iterations plus SRP is too expensive to repeat per
 * test. Every test signs that one account back in on its own fresh context and
 * creates its own vault, so no test can see another's items.
 */

/** One SRP handshake plus a vault, an item or two, and their assertions. */
const TEST_BUDGET_MS = 180000;

/** A valid base32 TOTP secret; the form refuses anything else. */
const TOTP_SECRET = "JBSWY3DPEHPK3PXP";

// Reading back a copied value needs both halves of the clipboard permission in
// Chromium; `navigator.clipboard.readText()` rejects without them.
test.use({ permissions: ["clipboard-read", "clipboard-write"] });

let user: TestUser;

test.beforeAll(async ({ browser }) => {
	test.setTimeout(300000);
	const context = await browser.newContext();
	try {
		user = await signUp(await context.newPage(), generateTestUser());
	} finally {
		await context.close();
	}
});

test("a login item is created with a custom field, edited, and moved to trash", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await createVault(page, `Logins ${nanoid(6)}`);

	const item = generateTestLoginItem();
	const customFieldValue = `custom-${nanoid(6)}`;
	const itemId = await createItem(page, "login", async (sheet) => {
		await sheet.locator("#title").fill(item.title);
		await sheet.locator("#username").fill(item.username);
		await sheet.locator("#password").fill(item.password);
		await sheet.locator("#url").fill(item.url);
		await addLine(page, uiText("item_step_note"));
		await sheet.locator("#notes").fill(item.notes ?? "");
		await addLine(page, uiText("form_own_field"));
		// The name of the field has the focus, and Tab leads to its value.
		await page.keyboard.type("API Key");
		await page.keyboard.press("Tab");
		await page.keyboard.type(customFieldValue);
	});

	const pane = itemCard(page);
	expect(await openItemId(page)).toBe(itemId);
	await expect(pane.getByRole("heading", { name: item.title })).toBeVisible();
	await expect(detailRow(pane, uiText("item_step_username"))).toContainText(
		item.username,
	);
	await expect(
		pane.getByRole("link", {
			name: uiText("item_open_website", {
				website: new URL(item.url).hostname,
			}),
		}),
	).toHaveAttribute("href", item.url);
	await expect(pane.getByText(item.notes ?? "")).toBeVisible();
	// A custom field is rendered as a row labelled with the name the user typed.
	await expect(detailRow(pane, "API Key")).toContainText(customFieldValue);

	const editedTitle = `${item.title} edited`;
	const editedUsername = `${item.username}-edited`;
	await editItem(page, async (form) => {
		await form.locator("#title").fill(editedTitle);
		await form.locator("#username").fill(editedUsername);
	});

	await expect(itemRow(page, editedTitle)).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(itemRow(page, item.title)).toHaveCount(0);
	await expect(detailRow(pane, uiText("item_step_username"))).toContainText(
		editedUsername,
	);

	await trashItem(page, editedTitle);
	await expect(pane).toHaveCount(0);

	// It needs no question, because the message takes it back.
	await toastWithText(page, uiText("item_trashed", { title: editedTitle }))
		.getByRole("button", { name: uiText("undo") })
		.click();
	await expect(itemRow(page, editedTitle)).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
});

test("a password can be made, adjusted and made of words, and the form asks before it is lost", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await createVault(page, `Made ${nanoid(6)}`);
	const form = await openNewItem(page, "login");
	await form.locator("#title").fill("Not lost");
	const password = form.locator("#password");

	await form.getByTestId("make-password").click();
	await expect(password).toHaveValue(/^\S{16}$/);
	const first = await password.inputValue();
	await form
		.getByRole("button", { name: uiText("form_password_another") })
		.click();
	await expect(password).not.toHaveValue(first);

	await form
		.getByRole("button", { name: uiText("form_password_adjust") })
		.click();
	await form
		.getByRole("slider", { name: uiText("form_password_length") })
		.fill("30");
	await expect(password).toHaveValue(/^\S{30}$/);
	await form
		.getByRole("radio", { name: uiText("form_password_words") })
		.click();
	await expect(password).toHaveValue(/^[a-z]+(-[a-z]+){3}-\d\d$/);

	// Another kind keeps the password, although a note has no place for it.
	const written = await password.inputValue();
	const chooseKind = async (name: string) => {
		await page.getByTestId("kind-choice").click();
		await page.getByRole("menuitemradio", { name }).click();
		// While it closes it is still in sight, and would pass for the next menu.
		await expect(page.getByRole("menu")).toHaveCount(0);
	};
	await chooseKind(uiText("item_kind_note"));
	const leftover = form.getByText(uiText("form_kind_hides"));
	await expect(leftover).toBeVisible();
	await form.locator("#note").fill("Ring twice");
	await chooseKind(uiText("item_kind_login"));
	await expect(leftover).toHaveCount(0);
	await expect(password).toHaveValue(written);
	await expect(form.locator("#notes")).toHaveValue("Ring twice");

	// A menu takes the first Escape for itself.
	await form.getByTestId("form-more").click();
	await expect(page.getByRole("menu")).toBeVisible();
	await page.keyboard.press("Escape");
	await expect(page.getByRole("menu")).toHaveCount(0);
	const question = page.getByTestId("loss-question");
	await expect(question).toHaveCount(0);

	await page.keyboard.press("Escape");
	await question.getByRole("button", { name: uiText("form_stay") }).click();
	await expect(form.locator("#title")).toHaveValue("Not lost");
	await page.keyboard.press("Escape");
	await question.getByRole("button", { name: uiText("form_leave") }).click();
	await expect(form).toBeHidden();
	await expect(itemRow(page, "Not lost")).toHaveCount(0);
});

test("a secure note is created, edited, and moved to trash", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await createVault(page, `Notes ${nanoid(6)}`);

	const note = generateTestSecureNote();
	await createItem(page, "secure-note", async (sheet) => {
		await sheet.locator("#title").fill(note.title);
		await sheet.locator("#note").fill(note.note);
	});

	const pane = itemCard(page);
	await expect(pane.getByRole("heading", { name: note.title })).toBeVisible();
	// The note is shown as it was written, line by line.
	const body = pane.locator("p").filter({ hasText: note.note.split("\n")[0] });
	await expect(body).toHaveText(note.note);

	const editedNote = `${note.note}\nAppended by the edit.`;
	await editItem(page, (form) => form.locator("#note").fill(editedNote));
	await expect(body).toHaveText(editedNote, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});

	await trashItem(page, note.title);
});

test("a credit card is created, its number revealed, edited, and moved to trash", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await createVault(page, `Cards ${nanoid(6)}`);

	const card = generateTestCreditCard();
	await createItem(page, "credit-card", async (sheet) => {
		await sheet.locator("#title").fill(card.title);
		await sheet.locator("#cardholderName").fill(card.cardholderName);
		await sheet.locator("#cardNumber").fill(card.cardNumber);
		await sheet.locator("#expiryDate").fill(card.expiryDate);
		await sheet.locator("#cvv").fill(card.cvv);
	});

	const pane = itemCard(page);
	await expect(pane.getByRole("heading", { name: card.title })).toBeVisible();
	await expect(detailRow(pane, uiText("item_value_holder"))).toContainText(
		card.cardholderName,
	);
	await expect(detailRow(pane, uiText("item_step_expiry"))).toContainText(
		card.expiryDate.replace("/", " / "),
	);

	const numberRow = detailRow(pane, uiText("item_step_number"));
	// Shown in groups of four, as it stands on the card.
	const shownNumber = card.cardNumber.replace(/(.{4})(?=.)/g, "$1 ");
	await expect(numberRow).not.toContainText(shownNumber);
	await revealValue(numberRow);
	await expect(numberRow).toContainText(shownNumber);

	const editedCardholder = `${card.cardholderName} II`;
	await editItem(page, (form) =>
		form.locator("#cardholderName").fill(editedCardholder),
	);
	await expect(detailRow(pane, uiText("item_value_holder"))).toContainText(
		editedCardholder,
		{ timeout: VAULT_READY_TIMEOUT_MS },
	);

	await trashItem(page, card.title);
});

test("an identity is created, edited, and moved to trash", async ({ page }) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await createVault(page, `Identities ${nanoid(6)}`);

	const suffix = nanoid(6);
	const title = `Test Identity ${suffix}`;
	const email = `identity-${suffix}@test.bittery.com`;
	await createItem(page, "identity", async (sheet) => {
		await sheet.locator("#title").fill(title);
		await sheet.locator("#firstName").fill("Ada");
		await sheet.locator("#lastName").fill("Lovelace");
		await sheet.locator("#email").fill(email);
	});

	const pane = itemCard(page);
	await expect(pane.getByRole("heading", { name: title })).toBeVisible();
	await expect(detailRow(pane, uiText("item_value_name"))).toContainText(
		"Ada Lovelace",
	);
	await expect(detailRow(pane, uiText("item_value_email"))).toContainText(
		email,
	);

	await editItem(page, (form) => form.locator("#lastName").fill("Byron"));
	await expect(detailRow(pane, uiText("item_value_name"))).toContainText(
		"Ada Byron",
		{ timeout: VAULT_READY_TIMEOUT_MS },
	);

	await trashItem(page, title);
});

test("an authenticator is created from a setup key, edited, and moved to trash", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await createVault(page, `Authenticators ${nanoid(6)}`);

	const title = `Test Authenticator ${nanoid(6)}`;
	await createItem(page, "totp", async (sheet) => {
		await sheet.locator("#title").fill(title);
		// What stands behind a QR code goes into the same field, and fills in all it knows.
		await sheet
			.locator("#totpSecret")
			.fill(
				`otpauth://totp/lena@example.org?secret=${TOTP_SECRET}&issuer=Test%20Issuer`,
			);
		await expect(sheet.locator("#totpAccountName")).toHaveValue(
			"lena@example.org",
		);
	});

	const pane = itemCard(page);
	await expect(pane.getByRole("heading", { name: title })).toBeVisible();
	await expect(pane.getByText("Test Issuer")).toBeVisible();
	// The card shows the code of this moment. The setup key itself stands only in the form.
	await expect(pane.getByText(/^\d{3}$/)).toHaveCount(2);
	await expect(pane).not.toContainText(TOTP_SECRET);

	await editItem(page, (form) =>
		form.locator("#totpIssuer").fill("Edited Issuer"),
	);
	await expect(pane.getByText("Edited Issuer")).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});

	await trashItem(page, title);
});

test("changing a login's password records the old one in history, and restoring it puts it back", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await createVault(page, `History ${nanoid(6)}`);

	const item = generateTestLoginItem();
	const secondPassword = `${item.password}-second`;
	await createItem(page, "login", async (sheet) => {
		await sheet.locator("#title").fill(item.title);
		await sheet.locator("#password").fill(item.password);
	});

	const pane = itemCard(page);
	const passwordRow = detailRow(pane, uiText("item_step_password"));

	const earlier = pane.getByRole("button", {
		name: uiText("item_earlier_show_one"),
	});
	await expect(earlier).toHaveCount(0);

	await editItem(page, (form) =>
		form.locator("#password").fill(secondPassword),
	);
	await revealValue(passwordRow);
	await expect(passwordRow).toContainText(secondPassword, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});

	await earlier.click();
	await expect(pane.getByText(item.password, { exact: true })).toBeVisible();
	await pane
		.getByRole("button", { name: uiText("item_earlier_restore") })
		.click();
	await expect(
		toastWithText(page, uiText("item_earlier_restored")),
	).toBeVisible();

	// A card that opens again starts concealed.
	await closeItem(page);
	await openItem(page, item.title);
	await revealValue(passwordRow);
	await expect(passwordRow).toContainText(item.password);
});

test("a login can be starred, its password revealed, and its password copied to the clipboard", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await createVault(page, `Actions ${nanoid(6)}`);

	const item = generateTestLoginItem();
	await createItem(page, "login", async (sheet) => {
		await sheet.locator("#title").fill(item.title);
		await sheet.locator("#username").fill(item.username);
		await sheet.locator("#password").fill(item.password);
	});

	const pane = itemCard(page);
	const passwordRow = detailRow(pane, uiText("item_step_password"));

	const star = page.getByTestId("item-favorite-button");
	await expect(star).toHaveAccessibleName(uiText("item_favorite_add"));
	await star.click();
	await expect(star).toHaveAttribute("aria-pressed", "true", {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(star).toHaveAccessibleName(uiText("item_favorite_remove"));

	await expect(passwordRow).not.toContainText(item.password);
	await revealValue(passwordRow);
	await expect(passwordRow).toContainText(item.password);

	await passwordRow
		.getByRole("button", {
			name: uiText("item_copy_step", { label: uiText("item_step_password") }),
		})
		.click();
	await expect
		.poll(() => page.evaluate(() => navigator.clipboard.readText()))
		.toBe(item.password);
});

test("a card is saved with its PIN and a file in one go, and both are there after a reload", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	const vaultId = await createVault(page, `Whole ${nanoid(6)}`);
	const card = generateTestCreditCard();
	await createItem(page, "credit-card", async (form) => {
		await form.locator("#title").fill(card.title);
		await form.locator("#cardNumber").fill(card.cardNumber);
		await form.locator("#expiryDate").fill(card.expiryDate);
		await form.locator("#pin").fill("4071");
		const choosing = page.waitForEvent("filechooser");
		await addLine(page, uiText("item_value_file"));
		await (await choosing).setFiles({
			name: "contract.txt",
			mimeType: "text/plain",
			buffer: Buffer.from("The contract of the card"),
		});
		await expect(form.getByTestId("file-line")).toContainText("contract.txt");
	});

	await reloadRoute(
		page,
		`/vaults/${vaultId}`,
		user.password,
		itemRow(page, card.title),
	);
	await openItem(page, card.title);
	const pin = detailRow(itemCard(page), uiText("item_value_pin"));
	await expect(pin).not.toContainText("4071");
	await revealValue(pin);
	await expect(pin).toContainText("4071");
	const downloading = page.waitForEvent("download");
	await fileButton(page, "contract.txt").click();
	expect((await downloading).suggestedFilename()).toBe("contract.txt");
});

test("a file of a new Item that finds no connection is not lost unnoticed", async ({
	page,
	context,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await createVault(page, `Offline file ${nanoid(6)}`);
	const title = `With file ${nanoid(6)}`;
	const form = await openNewItem(page, "login");
	await form.locator("#title").fill(title);
	await form.getByTestId("file-input").setInputFiles({
		name: "ticket.txt",
		mimeType: "text/plain",
		buffer: Buffer.from("Row 7"),
	});
	await context.setOffline(true);
	await form.getByTestId("item-form-submit-button").click();
	const left = page.getByTestId("files-left");
	await expect(left).toContainText("ticket.txt", {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await page.keyboard.press("Escape");
	await page
		.getByTestId("loss-question")
		.getByRole("button", { name: uiText("form_stay") })
		.click();
	await context.setOffline(false);
	await page.getByRole("button", { name: uiText("files_left_again") }).click();
	await expect(left).toHaveCount(0, { timeout: VAULT_READY_TIMEOUT_MS });
	await expect(fileButton(page, "ticket.txt")).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
});

test("a passkey that its website has forgotten goes with the edit that takes it out", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	const vaultName = `Passkeys ${nanoid(6)}`;
	const label = uiText("item_value_passkey");
	const names = ["Old shop", "New shop"];
	// Only the Extension and the phones create one for a website. An import brings them along.
	const archive = new JSZip();
	archive.file(
		"export.json",
		JSON.stringify({
			version: "1",
			exportDate: "2026-01-01T00:00:00Z",
			exportedBy: { email: user.email },
			vaults: [{ id: "passkeys", name: vaultName, type: "personal" }],
			items: [
				{
					id: "shop",
					vaultId: "passkeys",
					category: "login",
					favorite: false,
					createdAt: "2026-01-01T00:00:00Z",
					updatedAt: "2026-01-01T00:00:00Z",
					data: {
						title: "Shop",
						passkeys: names.map((rpName, index) => ({
							credentialId: `cGFzc2tleS0${index}`,
							rpId: "shop.example",
							rpName,
							userHandle: "dXNlci03",
							userName: "lena",
							userDisplayName: "Lena",
							privateKey: "cHJpdmF0ZQ==",
							publicKey: "cHVibGlj",
							algorithm: -7,
							signCount: 0,
							transports: ["internal"],
							createdAt: "2026-01-01T00:00:00Z",
						})),
					},
				},
			],
			metadata: { totalItems: 1, totalVaults: 1 },
		}),
	);
	await openSettings(page);
	const settings = await openSetting(page, "import");
	await settings.getByTestId("import-provider-bittery-bttrx").click();
	await settings.getByTestId("import-file-input").setInputFiles({
		name: "passkeys.bttrx",
		mimeType: "application/zip",
		buffer: await archive.generateAsync({ type: "nodebuffer" }),
	});
	await settings.getByTestId("import-confirm-button").click();
	await settings
		.getByTestId("import-done")
		.getByRole("button", { name: uiText("import_to_items") })
		.click({ timeout: VAULT_READY_TIMEOUT_MS });
	await openItem(page, "Shop");
	const card = itemCard(page);
	for (const name of names) await expect(card).toContainText(name);

	const old = `${label} Old shop`;
	await editItem(page, async (form) => {
		const remove = form.getByRole("button", {
			name: uiText("form_remove", { name: old }),
		});
		await remove.click();
		await form.getByRole("button", { name: uiText("form_bring_back") }).click();
		await expect(form.getByTestId("passkey-line")).toHaveCount(2);
		await remove.click();
		await expect(form).toContainText(uiText("form_goes_when_saved"));
	});
	await expect(card).not.toContainText("Old shop");
	await expect(card).toContainText("New shop");
});

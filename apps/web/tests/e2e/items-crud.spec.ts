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
	closeItem,
	createItem,
	createVault,
	detailRow,
	itemCard,
	itemRow,
	openItem,
	openItemId,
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
 * iterations plus SRP and RSA key generation is far too expensive to repeat per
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
		await sheet.locator("#notes").fill(item.notes ?? "");
		await sheet
			.getByRole("button", {
				name: uiText("vaults_detail_items_form_login_action_add_custom_field"),
			})
			.click();
		await sheet
			.getByPlaceholder(
				uiText("vaults_detail_items_form_login_placeholder_custom_field_label"),
			)
			.fill("API Key");
		await sheet
			.getByPlaceholder(
				uiText("vaults_detail_items_form_login_placeholder_custom_field_value"),
			)
			.fill(customFieldValue);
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
	await page.getByTestId("item-edit-button").click();
	const editSheet = page.getByTestId("edit-item-dialog");
	await expect(editSheet).toBeVisible();
	await editSheet.locator("#title").fill(editedTitle);
	await editSheet.locator("#username").fill(editedUsername);
	await editSheet.getByTestId("item-form-submit-button").click();
	await expect(editSheet).toBeHidden();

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

test("a click beside or Escape closes only the password generator, not the form below", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await createVault(page, `Layers ${nanoid(6)}`);
	await page.getByTestId("new-item-button").click();
	const sheet = page.getByTestId("create-item-sheet");
	await sheet.getByTestId("item-category-login").click();
	await sheet.locator("#title").fill("Not lost");

	const opener = sheet.getByRole("button", {
		name: uiText("vaults_detail_items_form_login_action_generate_password"),
	});
	const generator = page.getByText(uiText("password_generator_title"));
	for (const close of [
		() => page.mouse.click(5, 5),
		() => page.keyboard.press("Escape"),
	]) {
		await opener.click();
		await expect(generator).toBeVisible();
		await close();
		await expect(generator).toBeHidden();
		await expect(sheet.locator("#title")).toHaveValue("Not lost");
	}
	await expect(opener).toBeFocused();

	await page.keyboard.press("Escape");
	await expect(sheet).toBeHidden();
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
	await page.getByTestId("item-edit-button").click();
	const editSheet = page.getByTestId("edit-item-dialog");
	await expect(editSheet).toBeVisible();
	await editSheet.locator("#note").fill(editedNote);
	await editSheet.getByTestId("item-form-submit-button").click();
	await expect(editSheet).toBeHidden();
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
	await page.getByTestId("item-edit-button").click();
	const editSheet = page.getByTestId("edit-item-dialog");
	await expect(editSheet).toBeVisible();
	await editSheet.locator("#cardholderName").fill(editedCardholder);
	await editSheet.getByTestId("item-form-submit-button").click();
	await expect(editSheet).toBeHidden();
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

	await page.getByTestId("item-edit-button").click();
	const editSheet = page.getByTestId("edit-item-dialog");
	await expect(editSheet).toBeVisible();
	await editSheet.locator("#lastName").fill("Byron");
	await editSheet.getByTestId("item-form-submit-button").click();
	await expect(editSheet).toBeHidden();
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
	// Every letter of an ordinary word can be part of a setup key. The form asks before it reads this.
	await page.evaluate(() => navigator.clipboard.writeText("hello"));

	const title = `Test Authenticator ${nanoid(6)}`;
	await createItem(page, "totp", async (sheet) => {
		// The category opens on an import screen; typing a key is behind this.
		await sheet
			.getByRole("button", {
				name: uiText(
					"vaults_detail_items_form_totp_action_enter_setup_key_manually",
				),
			})
			.click();
		await sheet.locator("#title").fill(title);
		await sheet.locator("#totpSecret").fill(TOTP_SECRET);
		await sheet.locator("#totpIssuer").fill("Test Issuer");
	});

	const pane = itemCard(page);
	await expect(pane.getByRole("heading", { name: title })).toBeVisible();
	await expect(pane.getByText("Test Issuer")).toBeVisible();
	// The card shows the code of this moment. The setup key itself stands only in the form.
	await expect(pane.getByText(/^\d{3}$/)).toHaveCount(2);
	await expect(pane).not.toContainText(TOTP_SECRET);

	await page.getByTestId("item-edit-button").click();
	const editSheet = page.getByTestId("edit-item-dialog");
	await expect(editSheet).toBeVisible();
	await editSheet.locator("#totpIssuer").fill("Edited Issuer");
	await editSheet.getByTestId("item-form-submit-button").click();
	await expect(editSheet).toBeHidden();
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

	await page.getByTestId("item-edit-button").click();
	const editSheet = page.getByTestId("edit-item-dialog");
	await expect(editSheet).toBeVisible();
	await editSheet.locator("#password").fill(secondPassword);
	await editSheet.getByTestId("item-form-submit-button").click();
	await expect(editSheet).toBeHidden();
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

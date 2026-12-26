import type { Page } from "@playwright/test";
import { nanoid } from "nanoid";
import {
	expect,
	generateTestCreditCard,
	generateTestLoginItem,
	generateTestUser,
	signIn,
	signUp,
	type TestUser,
	test,
} from "../fixtures/auth";
import { type MessageLocale, uiTextIn } from "../fixtures/messages";
import {
	createItem,
	createVault,
	detailRow,
	itemCard,
	openItem,
	reloadRoute,
	revealValue,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

/** What happens to a secret after a person has shown or copied it. */

/** One SRP handshake plus a vault, a few items, and their assertions. */
const TEST_BUDGET_MS = 180000;
const CLEAR_AFTER_MS = 30000;

// Reading the clipboard back needs both halves of the permission.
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

function row(page: Page, labelKey: string, locale: MessageLocale = "en") {
	return detailRow(itemCard(page), uiTextIn(locale, labelKey));
}

const PASSWORD = "item_step_password";
const USERNAME = "item_step_username";
const CARD_NUMBER = "item_step_number";
const CVV = "item_step_cvv";

async function createLogin(page: Page) {
	const item = generateTestLoginItem();
	await createItem(page, "login", async (sheet) => {
		await sheet.locator("#title").fill(item.title);
		await sheet.locator("#username").fill(item.username);
		await sheet.locator("#password").fill(item.password);
	});
	return item;
}

async function createCard(page: Page, cardNumber: string, cvv: string) {
	const card = { ...generateTestCreditCard(), cardNumber, cvv };
	await createItem(page, "credit-card", async (sheet) => {
		await sheet.locator("#title").fill(card.title);
		await sheet.locator("#cardholderName").fill(card.cardholderName);
		await sheet.locator("#cardNumber").fill(card.cardNumber);
		await sheet.locator("#expiryDate").fill(card.expiryDate);
		await sheet.locator("#cvv").fill(card.cvv);
	});
	return card;
}

/** As it stands on the card. */
const grouped = (cardNumber: string) =>
	cardNumber.replace(/(.{4})(?=.)/g, "$1 ");

function clipboardText(page: Page): Promise<string> {
	return page.evaluate(() => navigator.clipboard.readText());
}

/**
 * Playwright keeps every page focused, so the refusal a browser gives a tab
 * without the focus is played here.
 */
async function leaveTab(page: Page): Promise<void> {
	await page.evaluate(() => {
		Object.defineProperty(navigator.clipboard, "writeText", {
			configurable: true,
			value: () =>
				Promise.reject(
					new DOMException("Document is not focused.", "NotAllowedError"),
				),
		});
	});
}

/** The first click after coming back is what every browser accepts. */
async function comeBack(page: Page): Promise<void> {
	await page.evaluate(() =>
		Reflect.deleteProperty(navigator.clipboard, "writeText"),
	);
	await itemCard(page).getByRole("heading").click();
}

async function copyInAnotherApp(page: Page, text: string): Promise<void> {
	await page.evaluate(
		(value) => Clipboard.prototype.writeText.call(navigator.clipboard, value),
		text,
	);
}

test("a shown value is hidden again when another entry opens", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await createVault(page, `Shown ${nanoid(6)}`);

	const firstLogin = await createLogin(page);
	const secondLogin = await createLogin(page);
	await revealValue(row(page, PASSWORD));
	await expect(row(page, PASSWORD)).toContainText(secondLogin.password);
	await openItem(page, firstLogin.title);
	await expect(row(page, USERNAME)).toContainText(firstLogin.username);
	await expect(row(page, PASSWORD)).not.toContainText(firstLogin.password);

	const firstCard = await createCard(page, "4111111111111111", "123");
	const secondCard = await createCard(page, "5555555555554444", "456");
	// Each value has a button of its own, and shows nothing but itself.
	await revealValue(row(page, CARD_NUMBER));
	await expect(row(page, CARD_NUMBER)).toContainText(
		grouped(secondCard.cardNumber),
	);
	await expect(row(page, CVV)).not.toContainText(secondCard.cvv);
	await revealValue(row(page, CVV));
	await expect(row(page, CVV)).toContainText(secondCard.cvv);
	await openItem(page, firstCard.title);
	await expect(row(page, CARD_NUMBER)).toBeVisible();
	await expect(row(page, CARD_NUMBER)).not.toContainText(
		grouped(firstCard.cardNumber),
	);
	await expect(row(page, CVV)).not.toContainText(firstCard.cvv);
});

test("a copied value leaves the clipboard once the browser allows it", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await createVault(page, `Copied ${nanoid(6)}`);
	const item = await createLogin(page);
	await page.clock.install();

	async function copy(labelKey: string, value: string): Promise<void> {
		await row(page, labelKey)
			.getByRole("button", {
				name: uiTextIn("en", "item_copy_step", {
					label: uiTextIn("en", labelKey),
				}),
			})
			.click();
		await expect.poll(() => clipboardText(page)).toBe(value);
	}

	await test.step("it waits for the person to come back", async () => {
		await copy(PASSWORD, item.password);
		await leaveTab(page);
		await page.clock.fastForward(CLEAR_AFTER_MS);
		expect(await clipboardText(page)).toBe(item.password);
		await comeBack(page);
		await expect.poll(() => clipboardText(page)).toBe("");
	});

	await test.step("a second copy gets its own time", async () => {
		await copy(PASSWORD, item.password);
		await page.clock.fastForward(CLEAR_AFTER_MS - 5000);
		await copy(PASSWORD, item.password);
		await page.clock.fastForward(CLEAR_AFTER_MS - 5000);
		expect(await clipboardText(page)).toBe(item.password);
		await page.clock.fastForward(5000);
		await expect.poll(() => clipboardText(page)).toBe("");
	});

	await test.step("a user name is no secret and stays", async () => {
		await copy(PASSWORD, item.password);
		await copy(USERNAME, item.username);
		await page.clock.fastForward(CLEAR_AFTER_MS);
		await page.waitForTimeout(500);
		expect(await clipboardText(page)).toBe(item.username);
	});

	await test.step("what another app copied stays", async () => {
		await copy(PASSWORD, item.password);
		await leaveTab(page);
		await copyInAnotherApp(page, "a shopping list");
		await page.clock.fastForward(CLEAR_AFTER_MS);
		await comeBack(page);
		await page.waitForTimeout(1000);
		expect(await clipboardText(page)).toBe("a shopping list");
	});

	await test.step("without the permission to read it is cleared unseen", async () => {
		const context = page.context();
		await copy(PASSWORD, item.password);
		await context.clearPermissions();
		await context.grantPermissions(["clipboard-write"]);
		await leaveTab(page);
		await copyInAnotherApp(page, "a shopping list");
		await page.clock.fastForward(CLEAR_AFTER_MS);
		await comeBack(page);
		await context.grantPermissions(["clipboard-read", "clipboard-write"]);
		await expect.poll(() => clipboardText(page)).toBe("");
	});

	await test.step("Lock does not keep it there", async () => {
		await copy(PASSWORD, item.password);
		await page.getByTestId("user-menu").click();
		await page.getByTestId("lock-button").click();
		await expect(page.locator("#password")).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await page.clock.fastForward(CLEAR_AFTER_MS);
		await expect.poll(() => clipboardText(page)).toBe("");
	});
});

test("the buttons that show and copy have names in both languages", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await createVault(page, `Named ${nanoid(6)}`);
	await createLogin(page);

	async function expectNames(locale: MessageLocale): Promise<void> {
		const button = (labelKey: string, name: string) =>
			row(page, labelKey, locale).getByRole("button", { name, exact: true });
		for (const labelKey of [USERNAME, PASSWORD])
			await expect(
				button(
					labelKey,
					uiTextIn(locale, "item_copy_step", {
						label: uiTextIn(locale, labelKey),
					}),
				),
			).toHaveCount(1);
		const names = { label: uiTextIn(locale, PASSWORD) };
		const show = button(
			PASSWORD,
			uiTextIn(locale, "vaults_detail_items_detail_action_show_field", names),
		);
		await show.click();
		await button(
			PASSWORD,
			uiTextIn(locale, "vaults_detail_items_detail_action_hide_field", names),
		).click();
		await expect(show).toHaveCount(1);
	}

	await expectNames("en");
	await page.evaluate(() => localStorage.setItem("bittery.locale", "de"));
	const { pathname, search } = new URL(page.url());
	await reloadRoute(
		page,
		pathname + search,
		user.password,
		page.getByText(uiTextIn("de", PASSWORD), { exact: true }),
	);
	await expectNames("de");
});

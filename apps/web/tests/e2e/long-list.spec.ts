import type { BrowserContext, Locator, Page } from "@playwright/test";
import {
	expect,
	generateTestUser,
	signUp,
	type TestUser,
	test,
} from "../fixtures/auth";
import { uiText } from "../fixtures/messages";
import {
	openAllItems,
	openItem,
	openSetting,
	openSettings,
	settingsPage,
	toastWithText,
	trashItem,
	unlock,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

/** A list that is much longer than the window, brought by an import that two tabs want to make. */

const COUNT = 900;
const title = (index: number) => `Place ${String(index).padStart(3, "0")}`;
const file = {
	name: "export.json",
	mimeType: "application/json",
	buffer: Buffer.from(
		JSON.stringify({
			encrypted: false,
			folders: [],
			items: Array.from({ length: COUNT }, (_, index) => ({
				type: 1,
				name: title(index),
				favorite: false,
				login: { username: "ada@example.test", password: `Secret-${index}` },
			})),
		}),
	),
};

let context: BrowserContext;
let page: Page;
let user: TestUser;

test.beforeAll(async ({ browser }) => {
	test.setTimeout(300_000);
	context = await browser.newContext();
	page = await context.newPage();
	user = await signUp(page, generateTestUser());
});
test.afterAll(() => context?.close());
test.describe.configure({ mode: "serial" });

async function chooseFile(tab: Page) {
	if (!(await settingsPage(tab).isVisible())) await openSettings(tab);
	const card = await openSetting(tab, "import");
	await card.getByTestId("import-provider-bitwarden").click();
	await card.getByTestId("import-file-input").setInputFiles(file);
	await expect(card.getByTestId("import-found")).toBeVisible();
	return card;
}

test("two tabs that import the same file bring everything once", async () => {
	test.setTimeout(240_000);
	const other = await context.newPage();
	await other.goto("/vaults");
	await unlock(other, user.password);
	const cards = [await chooseFile(page), await chooseFile(other)];
	await Promise.all(
		cards.map((card) => card.getByTestId("import-confirm-button").click()),
	);
	const ended = async () => {
		const states = await Promise.all(
			cards.map((card) => card.getByTestId("import-done").isVisible()),
		);
		return states.filter(Boolean).length;
	};
	await expect.poll(ended, { timeout: 120_000 }).toBe(1);
	const [mine, others] = cards as [Locator, Locator];
	const isMine = await mine.getByTestId("import-done").isVisible();
	await expect(isMine ? others : mine).toContainText(
		uiText("import_elsewhere_over"),
	);
	await other.close();
	await openAllItems(page);
	await sortBy(uiText("sort_by_name"));
	await expect(
		page.getByText(uiText("items_count", { count: COUNT }), { exact: true }),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
});

/** Chooses how the list is sorted. */
async function sortBy(name: string) {
	await page.getByTitle(uiText("sort"), { exact: true }).click();
	await page.getByRole("menuitemradio", { name, exact: true }).click();
}
/** How many rows are in sight right now. */
const rowsInSight = () =>
	page.getByTestId("item-row").evaluateAll(
		(rows) =>
			rows.filter((row) => {
				const { top, bottom } = row.getBoundingClientRect();
				return bottom > 0 && top < innerHeight;
			}).length,
	);
const scrollToMiddle = () =>
	page.evaluate(() =>
		scrollTo({
			top: document.documentElement.scrollHeight / 2,
			behavior: "instant",
		}),
	);

test("what somebody writes stays when they scroll far away and sort the list anew", async () => {
	await openItem(page, title(2));
	await page.getByTestId("item-edit-button").click();
	const name = page.getByTestId("edit-item-form").locator("#title");
	await name.fill("Written and not saved");
	await scrollToMiddle();
	await expect.poll(rowsInSight).toBeGreaterThan(5);
	await sortBy(uiText("sort_by_vault"));
	await expect(name).toHaveValue("Written and not saved");
	await sortBy(uiText("sort_by_name"));
	await expect(name).toHaveValue("Written and not saved");
	await page.getByRole("combobox", { name: uiText("search") }).fill("p");
	const question = page.getByTestId("loss-question");
	await question.getByRole("button", { name: uiText("form_leave") }).click();
	await expect(name).toHaveCount(0);
	await page.keyboard.press("Escape");
});

test("with text of 200 % there are rows in the middle of the list", async () => {
	const larger = await page.addStyleTag({ content: "html{font-size:200%}" });
	await scrollToMiddle();
	await expect.poll(rowsInSight).toBeGreaterThan(3);
	await larger.evaluate((style) => (style as HTMLElement).remove());
});

test("a message about an Item is gone when somebody locks", async () => {
	await page.evaluate(() => scrollTo({ top: 0, behavior: "instant" }));
	await openItem(page, title(1));
	await trashItem(page, title(1));
	await page.getByTestId("user-menu").click();
	await page.getByTestId("lock-button").click();
	await expect(page.locator("#password")).toBeVisible();
	await expect(
		toastWithText(page, uiText("item_trashed", { title: title(1) })),
	).toHaveCount(0);
});

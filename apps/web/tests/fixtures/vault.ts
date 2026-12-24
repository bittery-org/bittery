/**
 * Vault and item helpers for the vault E2E specs: they drive the real column,
 * the create-item sheet and the open card, so a spec spells out only what it
 * actually asserts.
 */
import {
	expect,
	type Locator,
	type Page,
	type TestInfo,
	test,
} from "@playwright/test";
import { uiText } from "./messages";

/** The categories the create-item sheet offers, spelled as their testid suffix. */
export type ItemCategory =
	"login" | "totp" | "secure-note" | "credit-card" | "identity";

/**
 * Bootstrapping a vault after a sign-in means fetching and decrypting every
 * item, which is well past the default expect timeout on a cold dev server.
 *
 * Sized for the worst case rather than the typical one: a browser context that
 * has never talked to this Vite dev server refetches the whole module graph,
 * and the dev server itself gets slower the longer a suite run goes on. A tight
 * budget here does not fail an assertion, it reports a route that never
 * rendered - which reads exactly like a product bug.
 */
export const VAULT_READY_TIMEOUT_MS = 60000;

/** The authed layout only exists once the account is unlocked. */
export function appShell(page: Page): Locator {
	return page.getByTestId("user-menu");
}

/** The toast carrying this copy; `.first()` because one action can raise several. */
export function toastWithText(page: Page, text: string): Locator {
	return page.locator("[data-sonner-toast]").filter({ hasText: text }).first();
}

/** The entry for one vault in the column - the link itself, not its wrapper. */
export function vaultNavLink(page: Page, vaultId: string): Locator {
	return page.locator(
		`[data-testid="vault-nav-link"][data-vault-id="${vaultId}"]`,
	);
}

/** One item row, addressed by its title. The card of an open Item is part of its row. */
export function itemRow(page: Page, title: string): Locator {
	return page.getByTestId("item-row").filter({
		has: page.locator(`[data-row-hit][title="${cssAttributeValue(title)}"]`),
	});
}

/** The titles the item list currently shows, top to bottom. */
export function itemRowTitles(page: Page): Promise<(string | null)[]> {
	return page
		.getByTestId("item-row")
		.locator("[data-row-hit]")
		.evaluateAll((rows) => rows.map((row) => row.getAttribute("title")));
}

/** Every change on the page has reached the Server. An open Item says it in its card, all others in their row. */
export async function expectAllSent(page: Page): Promise<void> {
	for (const sign of ["item-detail-status-pending", "item-status-pending"])
		await expect(page.getByTestId(sign)).toHaveCount(0, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
}

/** The open Item. There is only ever one. */
export function itemCard(page: Page): Locator {
	return page.getByTestId("item-card");
}

/** The id of the Item that is open. */
export async function openItemId(page: Page): Promise<string> {
	const id = await page
		.getByTestId("item-row")
		.filter({ has: itemCard(page) })
		.getAttribute("data-item-id", { timeout: VAULT_READY_TIMEOUT_MS });
	if (!id) throw new Error("The open Item has no id.");
	return id;
}

/** One line of the open Item, found by its label. */
export function detailRow(card: Locator, label: string): Locator {
	return card
		.getByText(label, { exact: true })
		.locator(
			'xpath=ancestor::div[@data-step or contains(@class,"group/value")][1]',
		);
}

/** Reveal a concealed value, proving that it was hidden first and is shown after. */
export async function revealValue(row: Locator): Promise<void> {
	const button = (key: "ui_show" | "ui_hide") =>
		row.getByRole("button", { name: uiText(key), exact: true });
	await button("ui_show").click();
	await expect(button("ui_hide")).toHaveCount(1);
}

/** Create a vault from the column and return its id, taken from the URL. */
export async function createVault(
	page: Page,
	name: string,
	options: {
		iconLabel?: string;
		type?: "personal" | "team";
		picture?: { name: string; mimeType: string; buffer: Buffer };
	} = {},
): Promise<string> {
	const createButton = page.getByTestId("new-vault-button");
	await expect(createButton).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await createButton.click();
	const dialog = page.getByTestId("create-vault-dialog");
	await expect(dialog).toBeVisible();
	await dialog.locator("#name").fill(name);
	await expect(dialog.locator("#name")).toHaveValue(name);
	if (options.iconLabel) {
		await dialog.getByRole("button", { name: options.iconLabel }).click();
	}
	if (options.picture)
		await dialog.locator('input[type="file"]').setInputFiles(options.picture);
	if (options.type === "team") {
		await dialog
			.getByRole("button", {
				name: uiText("vaults_create_dialog_type_team"),
				exact: true,
			})
			.click();
	}
	await page.getByTestId("create-vault-submit-button").click();
	await expect(dialog).toBeHidden();

	// Creating navigates to the new Vault.
	await expect(
		page.getByTestId("vault-detail-list").getByRole("heading", { name }),
	).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	return vaultIdFromUrl(page);
}

/**
 * How long one navigation attempt gets before it is retried. The last attempt
 * gets `VAULT_READY_TIMEOUT_MS` instead, so a route that is merely slow is
 * never reloaded out from under itself.
 */
const ROUTE_ATTEMPT_TIMEOUT_MS = 20000;

/** Navigations before `gotoRoute` gives up and asserts. */
const ROUTE_ATTEMPTS = 3;

/**
 * The budget one navigation gets under `E2E_STRICT_ROUTES=1`, where the retry
 * loop is off entirely - short enough that a stalled chunk fails rather than
 * being waited out.
 */
const STRICT_ROUTE_TIMEOUT_MS = 15000;

/**
 * Record that a route had to be re-issued, so the count of `route-retry`
 * annotations in the JSON report measures how much the dev server is
 * struggling. Without it a passing run cannot be told apart from one that
 * passed only because this helper absorbed a 20-second stall.
 */
function recordRouteRetry(url: string): void {
	let info: TestInfo;
	try {
		info = test.info();
	} catch {
		// The only way `test.info()` throws is with no test to attach the
		// annotation to; the retry it would have recorded still happens.
		return;
	}
	info.annotations.push({ type: "route-retry", description: url });
}

/**
 * Go to a route and wait for the element that proves it rendered, repeating the
 * navigation in between if it does not. Retries are bounded and the last attempt
 * asserts; `E2E_STRICT_ROUTES=1` drops them. See `apps/web/tests/CONTEXT.md`.
 *
 * A signed-in page navigates inside the running app: the Runtime keeps the keys in
 * memory only, so a new document would come back locked.
 */
export async function gotoRoute(
	page: Page,
	url: string,
	ready: Locator,
): Promise<void> {
	const signedIn = await appShell(page).isVisible();
	const navigate = async () => {
		if (signedIn) {
			// The router listens to the History API.
			await page.evaluate((to) => window.history.pushState(null, "", to), url);
		} else {
			await page.goto(url);
		}
	};
	await navigate();

	if (process.env.E2E_STRICT_ROUTES === "1") {
		await expect(
			ready,
			`${url} never rendered; the page ended up at ${page.url()}`,
		).toBeVisible({ timeout: STRICT_ROUTE_TIMEOUT_MS });
		return;
	}

	for (let attempt = 1; attempt < ROUTE_ATTEMPTS; attempt += 1) {
		const rendered = await ready
			.waitFor({ state: "visible", timeout: ROUTE_ATTEMPT_TIMEOUT_MS })
			.then(
				() => true,
				() => false,
			);
		if (rendered) {
			return;
		}
		recordRouteRetry(url);
		await navigate();
	}

	await expect(
		ready,
		`${url} never rendered; the page ended up at ${page.url()}`,
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
}

/** Load a route as a new document and unlock the way a person does, which leads back to it. */
export async function reloadRoute(
	page: Page,
	url: string,
	password: string,
	ready: Locator,
): Promise<void> {
	await page.goto(url);
	await unlock(page, password);
	await page.waitForURL((at) => at.pathname + at.search === url, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(ready).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
}

/** Enter the master password on the lock screen. */
export async function unlock(page: Page, password: string): Promise<void> {
	const input = page.locator("#password");
	await expect(input).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await input.fill(password);
	await input.press("Enter");
}

/** What the browser reports when a person comes back to the tab. */
export async function returnToTab(page: Page): Promise<void> {
	await page.evaluate(() =>
		window.dispatchEvent(new Event("visibilitychange")),
	);
}

/** Open a Vault through the app, preserving the process-owned Runtime and its live keys. */
export async function openVault(page: Page, vaultId: string): Promise<void> {
	const link = vaultNavLink(page, vaultId);
	const head = page.locator(
		`[data-testid="vault-detail-list"][data-vault-id="${vaultId}"]`,
	);
	await expect(appShell(page)).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	// The settings have a column of their own.
	if (await settingsPage(page).isVisible()) await openAllItems(page);
	await expect(page.getByTestId("vault-nav-link").first()).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	// With many Vaults the column only has room for some of them.
	if (await link.isVisible()) await link.click();
	else await gotoRoute(page, `/vaults/${vaultId}`, head);
	await page.waitForURL((url) => url.pathname === `/vaults/${vaultId}`);
	await expect(head).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
}

/** Open the settings from the account menu. A new document would start locked. */
export async function openSettings(page: Page): Promise<void> {
	await page.getByTestId("user-menu").click();
	await page
		.getByRole("menuitem", { name: uiText("settings"), exact: true })
		.click();
	await expect(settingsPage(page)).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
}

/** The row on top of the settings: whose they are. */
export const settingsPage = (page: Page): Locator =>
	page.getByTestId("setting-person");

/** Open one setting where it stands. Answers its card. */
export async function openSetting(
	page: Page,
	id:
		| "person"
		| "password"
		| "kit"
		| "devices"
		| "import"
		| "export"
		| "travel"
		| "delete",
): Promise<Locator> {
	const row = page.getByTestId(`setting-${id}`);
	await row.locator("[data-row-hit]").click();
	const card = row.getByTestId("setting-card");
	await expect(card).toBeVisible();
	return card;
}

/** Leave the page for the list of everything. */
export async function openAllItems(page: Page): Promise<void> {
	await page.locator('.app-header nav a[href="/vaults"]').click();
	await page.waitForURL((url) => url.pathname === "/vaults" && !url.search);
}

/**
 * Create one item in the vault the page is showing and return its id.
 *
 * `fill` receives the open sheet, already switched to the chosen category's
 * form.
 */
export async function createItem(
	page: Page,
	category: ItemCategory,
	fill: (sheet: Locator) => Promise<void>,
): Promise<string> {
	await page.getByTestId("new-item-button").click();
	const sheet = page.getByTestId("create-item-sheet");
	await expect(sheet).toBeVisible();
	await sheet.getByTestId(`item-category-${category}`).click();
	await fill(sheet);
	const title = await sheet.locator("#title").inputValue();
	await sheet.getByTestId("item-form-submit-button").click();
	await expect(sheet).toBeHidden();

	// Creating opens the new item, and that is the proof that it exists and decrypts.
	await expect(
		itemCard(page).getByRole("heading", { name: title, exact: true }),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	return openItemId(page);
}

/** Open an Item from the list, unless it is open already. */
export async function openItem(page: Page, title: string): Promise<void> {
	const row = itemRow(page, title);
	await expect(row).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	const card = row.getByTestId("item-card");
	if (!(await card.isVisible())) await row.locator("[data-row-hit]").click();
	await expect(card).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
}

/** Close the open Item with Escape. */
export async function closeItem(page: Page): Promise<void> {
	await page.keyboard.press("Escape");
	await expect(itemCard(page)).toHaveCount(0);
}

/** Give an Item another title, and wait until the list shows it. */
export async function renameItem(
	page: Page,
	from: string,
	to: string,
): Promise<void> {
	await openItem(page, from);
	await page.getByTestId("item-edit-button").click();
	const sheet = page.getByTestId("edit-item-dialog");
	await sheet.locator("#title").fill(to);
	await sheet.getByTestId("item-form-submit-button").click();
	await expect(sheet).toBeHidden();
	await expect(itemRow(page, to)).toBeVisible();
}

/** Open the `...` menu of the open Item, which holds move, files, links and delete. */
export async function openItemMenu(page: Page): Promise<void> {
	// Clicked while the previous menu is still closing, the trigger leaves it closed.
	const menu = page.getByRole("menu");
	await expect(menu).toHaveCount(0);
	await page.getByTestId("item-menu-button").click();
	await expect(menu).toBeVisible();
}

/** Move the open Item to the Trash. That needs no question, because it can be undone. */
export async function trashItem(page: Page, title: string): Promise<void> {
	await openItemMenu(page);
	await page.getByTestId("item-delete-button").click();
	await expect(
		toastWithText(page, uiText("item_trashed", { title })),
	).toBeVisible();
	await expect(itemRow(page, title)).toHaveCount(0);
}

/** Move the open Item to another Vault. The page goes along. */
export async function moveItem(
	page: Page,
	title: string,
	target: { id: string; name: string },
): Promise<void> {
	await openItemMenu(page);
	await page.getByTestId("item-move-button").click();
	const dialog = page.getByRole("dialog", {
		name: uiText("item_move_title", { title }),
	});
	await dialog
		.getByRole("button", { name: uiText("item_move_target"), exact: true })
		.click();
	await page.getByRole("option", { name: target.name }).click();
	await dialog
		.getByRole("button", { name: uiText("item_move_action"), exact: true })
		.click();
	await page.waitForURL(`**/vaults/${target.id}**`);
	await expect(itemRow(page, title)).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
}

/** The dialog that adds, renames and removes the files of the open Item. */
export async function openFiles(page: Page): Promise<Locator> {
	await openItemMenu(page);
	await page.getByTestId("item-files-button").click();
	const dialog = page.getByTestId("item-files-dialog");
	await expect(dialog).toBeVisible();
	return dialog;
}

/** Add a file to the open Item and return the id of the stored file. */
export async function attachFile(
	page: Page,
	name: string,
	contents: Buffer,
): Promise<string> {
	const dialog = await openFiles(page);
	const choosing = page.waitForEvent("filechooser");
	await dialog
		.getByRole("button", {
			name: uiText("vaults_detail_items_attachments_action_attach_file"),
			exact: true,
		})
		.click();
	await (await choosing).setFiles({
		name,
		mimeType: "text/plain",
		buffer: contents,
	});
	await dialog
		.getByRole("button", {
			name: uiText("vaults_detail_items_attachments_action_upload"),
			exact: true,
		})
		.click();
	const row = dialog
		.getByTestId("attachment-row")
		.filter({ has: page.getByText(name, { exact: true }) });
	await expect(row).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	const id = await row.getAttribute("data-attachment-id");
	if (!id) throw new Error("The stored file has no identity.");
	await page.keyboard.press("Escape");
	await expect(dialog).toBeHidden();
	return id;
}

/** The button in the open Item that opens one of its files. */
export function fileButton(page: Page, name: string): Locator {
	return itemCard(page).getByRole("button", {
		name: uiText("item_file_download", { name }),
	});
}

function vaultIdFromUrl(page: Page): string {
	const vaultId = new URL(page.url()).pathname.split("/").pop();
	if (!vaultId) {
		throw new Error(`No vault id in ${page.url()}`);
	}
	return vaultId;
}

/** Test titles are generated, but an unescaped quote would still break the selector. */
export function cssAttributeValue(value: string): string {
	return value.replace(/["\\]/g, "\\$&");
}

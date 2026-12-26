/**
 * Vault and item helpers for the vault E2E specs: they drive the real column,
 * the form of a new Item and the open card, so a spec spells out only what it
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

/** The kinds of a new Item, and what the title of its form calls them. */
const KIND_NAMES = {
	login: "item_kind_login",
	totp: "item_kind_authenticator",
	"secure-note": "item_kind_note",
	"credit-card": "item_kind_card",
	identity: "item_kind_identity",
} as const;
export type ItemCategory = keyof typeof KIND_NAMES;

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
	await row.getByRole("button", { name: /^Show / }).click();
	await expect(row.getByRole("button", { name: /^Hide / })).toHaveCount(1);
}

/** Create a vault from the column and return its id, taken from the URL. */
export async function createVault(
	page: Page,
	name: string,
	options: {
		iconLabel?: string;
		shortForm?: string;
		type?: "personal" | "team";
		picture?: { name: string; mimeType: string; buffer: Buffer };
	} = {},
): Promise<string> {
	const createButton = page.getByTestId("new-vault-button");
	await expect(createButton).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await createButton.click();
	const dialog = page.getByTestId("new-vault-dialog");
	await expect(dialog).toBeVisible();
	await dialog.locator("#vault-name").fill(name);
	await expect(dialog.locator("#vault-name")).toHaveValue(name);
	if (options.iconLabel || options.picture)
		await dialog.getByTestId("vault-look-button").click();
	if (options.iconLabel)
		await dialog.getByRole("radio", { name: options.iconLabel }).click();
	if (options.picture)
		await dialog.locator('input[type="file"]').setInputFiles(options.picture);
	if (options.shortForm)
		await dialog.locator("#vault-short-form").fill(options.shortForm);
	await dialog.getByTestId("vault-save-button").click();
	await expect(dialog).toBeHidden();

	// Creating navigates to the new Vault.
	await expect(
		page.getByTestId("vault-detail-list").getByRole("heading", { name }),
	).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	if (options.type === "team") await makeVaultShared(page);
	return vaultIdFromUrl(page);
}

/** Let others into the Vault on the page. The dialog with its members opens next, and closes again here. */
export async function makeVaultShared(page: Page): Promise<void> {
	await page.getByTestId("vault-menu-button").click();
	await page.getByTestId("make-shared-button").click();
	await page.getByTestId("make-shared-confirm-button").click();
	await expect(page.getByTestId("members-dialog")).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await closeVaultMembers(page);
}

/** Open the members of the Vault on the page. */
export async function openVaultMembers(page: Page): Promise<Locator> {
	await page.getByTestId("vault-menu-button").click();
	await page.getByTestId("vault-members-button").click();
	const dialog = page.getByTestId("members-dialog");
	await expect(dialog).toBeVisible();
	return dialog;
}

/** A list that is still closing inside the dialog takes the first Escape. */
export async function closeVaultMembers(page: Page): Promise<void> {
	await expect(async () => {
		await page.keyboard.press("Escape");
		await expect(page.getByTestId("members-dialog")).toHaveCount(0, {
			timeout: 1000,
		});
	}).toPass();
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
		| "words"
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

/** Open the form of a new Item, for one kind of it. */
export async function openNewItem(
	page: Page,
	category: ItemCategory,
): Promise<Locator> {
	// It stands in the header, and on a narrow window in the bar at the bottom.
	await page
		.locator("[data-testid=new-item-button], .app-dock > button")
		.filter({ visible: true })
		.click();
	const dialog = page.getByTestId("new-item-dialog");
	await expect(dialog).toBeVisible();
	if (category !== "login") {
		await dialog.getByTestId("kind-choice").click();
		await page
			.getByRole("menuitemradio", { name: uiText(KIND_NAMES[category]) })
			.click();
	}
	return dialog;
}

/** Add a line to the open form, like a note or an own field. The new line has the focus. */
export async function addLine(page: Page, name: string): Promise<void> {
	await page.getByTestId("form-more").click();
	await page.getByRole("menuitem", { name, exact: true }).click();
	await expect(page.getByRole("menu")).toHaveCount(0);
}

/** Turn the open card into its form, change something, and save it. */
export async function editItem(
	page: Page,
	change: (form: Locator) => Promise<void>,
): Promise<void> {
	await page.getByTestId("item-edit-button").click();
	const form = page.getByTestId("edit-item-form");
	await expect(form).toBeVisible();
	await change(form);
	await form.getByTestId("item-form-submit-button").click();
	await expect(form).toBeHidden({ timeout: VAULT_READY_TIMEOUT_MS });
}

/**
 * Create one item in the vault the page is showing and return its id.
 *
 * `fill` receives the open form, already switched to the chosen category.
 */
export async function createItem(
	page: Page,
	category: ItemCategory,
	fill: (sheet: Locator) => Promise<void>,
): Promise<string> {
	const sheet = await openNewItem(page, category);
	await fill(sheet);
	const title = await sheet.locator("#title").inputValue();
	await sheet.getByTestId("item-form-submit-button").click();
	await expect(sheet).toBeHidden({ timeout: VAULT_READY_TIMEOUT_MS });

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
	await editItem(page, (form) => form.locator("#title").fill(to));
	await expect(itemRow(page, to)).toBeVisible();
}

/** Open the `...` menu of the open Item, which holds move, duplicate, links and delete. */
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
	await page.getByRole("option", { name: target.name }).click();
	await page.waitForURL(`**/vaults/${target.id}**`);
	await expect(itemRow(page, title)).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
}

/** Add a file to the open Item, in its form, and return the id of the stored file. */
export async function attachFile(
	page: Page,
	name: string,
	contents: Buffer,
): Promise<string> {
	await editItem(page, async (form) => {
		const choosing = page.waitForEvent("filechooser");
		await addLine(page, uiText("item_value_file"));
		await (await choosing).setFiles({
			name,
			mimeType: "text/plain",
			buffer: contents,
		});
		await expect(form.getByTestId("file-line").getByText(name)).toBeVisible();
	});
	const file = page.getByTestId("card-file").filter({ hasText: name });
	await expect(file).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	const id = await file.getAttribute("data-attachment-id");
	if (!id) throw new Error("The stored file has no identity.");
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

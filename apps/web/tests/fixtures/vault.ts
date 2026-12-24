/**
 * Vault and item helpers for the vault E2E specs: they drive the real sidebar,
 * the create-item sheet and the detail pane, so a spec spells out only what it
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
	return page.locator("#app-scroll-area");
}

/** The toast carrying this copy; `.first()` because one action can raise several. */
export function toastWithText(page: Page, text: string): Locator {
	return page.locator("[data-sonner-toast]").filter({ hasText: text }).first();
}

/** The sidebar entry for one vault - the link itself, not its wrapper. */
export function vaultNavLink(page: Page, vaultId: string): Locator {
	return page.locator(
		`[data-testid="vault-nav-link"][data-vault-id="${vaultId}"]`,
	);
}

/**
 * The `...` menu on a sidebar vault entry, which carries no testid: it lives in
 * the entry wrapper that has the vault's link as its direct child.
 */
export function vaultMenuTrigger(page: Page, vaultId: string): Locator {
	return page
		.locator(
			`div:has(> [data-testid="vault-nav-link"][data-vault-id="${vaultId}"])`,
		)
		.getByRole("button");
}

/** One item row, addressed by the title the list renders. */
export function itemRow(page: Page, title: string): Locator {
	return page.locator(
		`[data-testid="item-row"][data-item-title="${cssAttributeValue(title)}"]`,
	);
}

/** The titles the item list currently shows, top to bottom. */
export function itemRowTitles(page: Page): Promise<(string | null)[]> {
	return page
		.getByTestId("item-row")
		.evaluateAll((rows) =>
			rows.map((row) => row.getAttribute("data-item-title")),
		);
}

/**
 * One row of the item detail pane, found from its field label: the rows carry
 * no testid, and the label is the only text that identifies them.
 */
export function detailRow(pane: Locator, label: string): Locator {
	return pane
		.getByText(label, { exact: true })
		.locator('xpath=ancestor::div[contains(@class,"group/frow")][1]');
}

/** Reveal a concealed value, proving the row was hidden first and shown after. */
export async function revealValue(row: Locator): Promise<void> {
	const toggle = (action: "show" | "hide") =>
		row.getByRole("button", {
			name: uiText(`vaults_detail_items_detail_action_${action}_field`, {
				label: "",
			}).trim(),
		});
	await toggle("show").click();
	await expect(toggle("hide")).toHaveCount(1);
}

/** Create a vault from the sidebar and return its id, taken from the URL. */
export async function createVault(
	page: Page,
	name: string,
	options: {
		iconLabel?: string;
		type?: "personal" | "team";
		picture?: { name: string; mimeType: string; buffer: Buffer };
	} = {},
): Promise<string> {
	// The sidebar that owns this button only exists under /vaults.
	const createButton = page.getByTestId("new-vault-button");
	if (!(await createButton.isVisible())) {
		const inAppVaultLink = page.locator('a[href="/vaults"]').first();
		if (await inAppVaultLink.isVisible()) {
			await inAppVaultLink.click();
			await expect(createButton).toBeVisible({
				timeout: VAULT_READY_TIMEOUT_MS,
			});
		} else {
			await gotoRoute(page, "/vaults", createButton);
		}
	}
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

	// Creating navigates to the new vault, whose detail header is the only place
	// the new-item button exists.
	await expect(page.getByTestId("new-item-button")).toBeVisible({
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
	const target = vaultNavLink(page, vaultId);
	if (!(await target.isVisible())) {
		const vaults = page.locator('a[href="/vaults"]').first();
		await expect(vaults).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		await vaults.click();
	}
	await expect(target).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await target.click();
	await page.waitForURL((url) => url.pathname === `/vaults/${vaultId}`);
	await expect(page.getByTestId("vault-detail-list")).toHaveAttribute(
		"data-vault-id",
		vaultId,
		{ timeout: VAULT_READY_TIMEOUT_MS },
	);
	await expect(page.getByTestId("new-item-button")).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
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
	const pane = page.getByTestId("item-detail-pane");
	// The pane is always mounted and keeps showing whichever item was selected
	// before, so "the id is non-empty" is already true on a second create and
	// would hand back the *previous* item. The id it held going in is what the
	// new one has to differ from.
	const previousItemId =
		(await pane.count()) > 0 ? await pane.getAttribute("data-item-id") : null;

	await page.getByTestId("new-item-button").click();
	const sheet = page.getByTestId("create-item-sheet");
	await expect(sheet).toBeVisible();
	await sheet.getByTestId(`item-category-${category}`).click();
	await fill(sheet);
	await sheet.getByTestId("item-form-submit-button").click();
	await expect(sheet).toBeHidden();

	// Creating selects the new item, so the detail pane naming it is the proof
	// that the item exists and decrypts.
	if (previousItemId) {
		await expect(pane).not.toHaveAttribute("data-item-id", previousItemId, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
	}
	await expect(pane).toHaveAttribute("data-item-id", /.+/, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	const itemId = await pane.getAttribute("data-item-id");
	if (!itemId) {
		throw new Error("The detail pane lost its item id between two reads.");
	}
	return itemId;
}

/** Select an item in the list and wait for the detail pane to catch up. */
export async function openItem(page: Page, title: string): Promise<void> {
	const target = itemRow(page, title);
	await expect(target).toHaveAttribute("data-item-id", /.+/);
	const itemId = await target.getAttribute("data-item-id");
	if (!itemId) throw new Error("The target Item row lost its identity.");
	await target.click();
	await expect(page.getByTestId("item-detail-pane")).toHaveAttribute(
		"data-item-id",
		itemId,
		{ timeout: VAULT_READY_TIMEOUT_MS },
	);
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

/**
 * Open the detail pane's `...` menu, which holds star / move / delete. The
 * trigger has no testid and is the pane's only ellipsis button.
 */
export async function openItemMenu(page: Page): Promise<void> {
	// Clicked while the previous menu is still closing, the trigger leaves it closed.
	const menu = page.getByRole("menu");
	await expect(menu).toHaveCount(0);
	await page
		.getByTestId("item-detail-pane")
		.locator("button:has(svg.lucide-ellipsis)")
		.click();
	await expect(menu).toBeVisible();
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

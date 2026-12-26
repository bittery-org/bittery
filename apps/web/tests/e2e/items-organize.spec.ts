import type { Locator, Page } from "@playwright/test";
import { nanoid } from "nanoid";
import {
	expect,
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
	cssAttributeValue,
	detailRow,
	editItem,
	expectAllSent,
	itemCard,
	itemRow,
	itemRowTitles,
	moveItem,
	openAllItems,
	openItem,
	openVault,
	toastWithText,
	trashItem,
	unlock,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

/**
 * Finding items again once a vault has more than one: search, sorting, tags,
 * favorites, the trash round trip, and moving an item to another vault.
 *
 * One signup for the whole file, on a throwaway context. Every test signs that
 * account back in on a fresh context and seeds its own vault, so one test's
 * items can never satisfy another's assertion.
 */

/** One SRP handshake, a vault, up to three items, and their assertions. */
const TEST_BUDGET_MS = 180000;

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

test("an open card on a narrow window is all that somebody can reach", async ({
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const context = await browser.newContext({
		viewport: { width: 390, height: 800 },
	});
	const page = await context.newPage();
	await signIn(page, user);
	const tag = nanoid(6);
	for (const title of [`Bakery ${tag}`, `Cinema ${tag}`, `Doctor ${tag}`]) {
		await createItem(page, "login", (form) =>
			form.locator("#title").fill(title),
		);
		await closeItem(page);
	}
	const hit = (name: string) =>
		page.getByRole("button", { name: `${name} ${tag}`, exact: true });
	await hit("Cinema").focus();
	await page.keyboard.press("Enter");
	await expect(itemCard(page)).toBeVisible();
	// A screen reader finds neither the other rows nor the search behind the card.
	await expect(hit("Doctor")).toHaveCount(0);
	await expect(page.getByRole("combobox")).toHaveCount(0);

	/** What has the focus behind the card. A message stands above it, and may have the focus. */
	const behind = () =>
		page.evaluate(() => {
			const at = document.activeElement;
			if (!at?.closest(".app-frame") || at.closest("[data-card]")) return null;
			const { outerHTML, scrollHeight, clientHeight } = at;
			return `${outerHTML.slice(0, 300)} (${scrollHeight} in ${clientHeight})`;
		});
	for (const key of [
		...Array.from({ length: 15 }, () => "Tab"),
		"ControlOrMeta+k",
	]) {
		await page.keyboard.press(key);
		expect(await behind(), key).toBeNull();
	}
	await itemCard(page).locator("[data-row-hit]").focus();
	await page.keyboard.press("ArrowDown");
	expect(await behind()).toBeNull();

	await page.keyboard.press("Escape");
	await expect(hit("Cinema")).toBeFocused();
	await context.close();
});

/** The search is part of the page, and what it finds stands in place of the list. */
function searchField(page: Page): Locator {
	return page.getByRole("combobox", { name: uiText("search") });
}

/** Choose how the list is sorted. */
async function sortBy(page: Page, sorting: string): Promise<void> {
	await page.getByRole("button", { name: /^Sorted: / }).click();
	await page.getByRole("menuitemradio", { name: uiText(sorting) }).click();
}

/** Create a login whose only interesting property is its title. */
function seedLogin(page: Page, title: string): Promise<string> {
	return createItem(page, "login", async (sheet) => {
		await sheet.locator("#title").fill(title);
		await sheet.locator("#username").fill(`user-${title}`);
	});
}

test("search narrows the list to matching items and says so when nothing matches", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await createVault(page, `Search ${nanoid(6)}`);

	const suffix = nanoid(6);
	const alpha = `Alpha ${suffix}`;
	const beta = `Beta ${suffix}`;
	await seedLogin(page, alpha);
	await createItem(page, "secure-note", async (sheet) => {
		await sheet.locator("#title").fill(beta);
		await sheet.locator("#note").fill("nothing to see here");
	});
	await expect(page.getByTestId("item-row")).toHaveCount(2);

	const search = searchField(page);
	await search.fill("Alpha");
	await expect(itemRow(page, alpha)).toBeVisible();
	await expect(itemRow(page, beta)).toHaveCount(0);

	await search.fill("qqqqqqqq");
	await expect(page.getByTestId("item-row")).toHaveCount(0);
	await expect(
		page.getByText(uiText("search_nothing", { query: "qqqqqqqq" })),
	).toBeVisible();

	// Escape leads back to the list.
	await search.press("Escape");
	await expect(page.getByTestId("item-row")).toHaveCount(2);
});

test("the search opens an item, a tag and a vault from the keyboard", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	const suffix = nanoid(6);
	const vaultName = `Keyboard ${suffix}`;
	const vaultId = await createVault(page, vaultName);
	const title = `Reachable ${suffix}`;
	await seedLogin(page, title);
	await openAllItems(page);

	await page.keyboard.press("ControlOrMeta+k");
	const search = searchField(page);
	await expect(search).toBeFocused();
	await search.fill(title);
	await search.press("Enter");
	await expect(
		itemCard(page).getByRole("heading", { name: title }),
	).toBeVisible();

	// Escape closes the card first, and the search after it.
	await page.keyboard.press("Escape");
	await expect(itemCard(page)).toHaveCount(0);
	await expect(search).toHaveValue(title);

	await search.fill(vaultName);
	await search.press("Enter");
	await page.waitForURL(`**/vaults/${vaultId}`);
	await expect(search).toHaveValue("");
});

test("closing a card always leads to the list, however many were opened before", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await createVault(page, `Steps ${nanoid(6)}`);
	const suffix = nanoid(6);
	const [first, second] = [`First ${suffix}`, `Second ${suffix}`];
	await seedLogin(page, first);
	await seedLogin(page, second);

	// The new one is open. Another one takes its place, and Escape does not bring the new one back.
	await openItem(page, first);
	await closeItem(page);
	await expect(page.getByTestId("item-row")).toHaveCount(2);

	// The back button of the browser does the same.
	await openItem(page, first);
	await openItem(page, second);
	await page.goBack();
	await expect(itemCard(page)).toHaveCount(0);
	await expect(page.getByTestId("item-row")).toHaveCount(2);
});

test("sorting by the last change reorders the list", async ({ page }) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await createVault(page, `Sorting ${nanoid(6)}`);

	const suffix = nanoid(6);
	const zulu = `Zulu ${suffix}`;
	const alpha = `Alpha ${suffix}`;
	const mike = `Mike ${suffix}`;
	// A list of four has no choice of the order.
	const [bravo, tango] = [`Bravo ${suffix}`, `Tango ${suffix}`];
	// Creation order is deliberately not alphabetical. Nothing was used yet, so the name decides.
	for (const title of [zulu, alpha, tango, bravo, mike]) {
		await seedLogin(page, title);
		// The time of a change is the one of the Server, so the next Item waits for this one.
		await expectAllSent(page);
	}
	const byName = [alpha, bravo, mike, tango, zulu];
	await expect.poll(() => itemRowTitles(page)).toEqual(byName);

	await sortBy(page, "sort_by_change");
	await expect
		.poll(() => itemRowTitles(page))
		.toEqual([mike, bravo, tango, alpha, zulu]);

	await sortBy(page, "sort_by_name");
	await expect.poll(() => itemRowTitles(page)).toEqual(byName);
});

test("tagging an item adds a tag to the column that lists only the tagged items", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await createVault(page, `Tags ${nanoid(6)}`);

	const suffix = nanoid(6);
	const tagged = `Tagged ${suffix}`;
	const untagged = `Untagged ${suffix}`;
	const tagName = `tag-${suffix}`;
	await seedLogin(page, untagged);
	await seedLogin(page, tagged);

	await editItem(page, async () => {
		// The new line opens its list at once.
		await addLine(page, uiText("tags"));
		await page
			.getByRole("combobox", { name: uiText("tag_find") })
			.fill(tagName);
		await page
			.getByRole("button", { name: uiText("tag_new", { tag: tagName }) })
			.click();
		await page
			.getByRole("button", { name: uiText("ui_apply"), exact: true })
			.click();
	});
	await expect(
		itemCard(page).getByRole("button", { name: tagName }),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });

	const tagLink = page.locator(
		`[data-testid="tag-filter"][data-tag-name="${cssAttributeValue(tagName)}"]`,
	);
	await expect(tagLink).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await tagLink.click();

	await page.waitForURL("**/vaults/tag/**");
	await expect(itemRow(page, tagged)).toBeVisible();
	await expect(itemRow(page, untagged)).toHaveCount(0);

	// The address goes to the Server with a reload, and stands on the page to unlock.
	expect(page.url()).not.toContain(suffix);
	await page.reload();
	await unlock(page, user.password);
	await page.waitForURL((url) => url.pathname === "/vaults");
	await expect(itemRow(page, untagged)).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
});

test("starring an item lists it under Favorites, and unstarring empties that list", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await createVault(page, `Favorites ${nanoid(6)}`);

	const suffix = nanoid(6);
	const starred = `Starred ${suffix}`;
	const plain = `Plain ${suffix}`;
	await seedLogin(page, plain);
	await seedLogin(page, starred);

	const star = page.getByTestId("item-favorite-button");
	await star.click();
	await expect(star).toHaveAttribute("aria-pressed", "true", {
		timeout: VAULT_READY_TIMEOUT_MS,
	});

	await page.locator('.app-column a[href="/vaults/favorites"]').click();
	await expect(page).toHaveURL(/\/vaults\/favorites$/);
	await expect(itemRow(page, starred)).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(itemRow(page, plain)).toHaveCount(0);

	await openItem(page, starred);
	await star.click();
	await expect(itemRow(page, starred)).toHaveCount(0, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
});

test("a trashed item can be restored, and deleting it forever removes it for good", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	const vaultName = `Trash ${nanoid(6)}`;
	const vaultId = await createVault(page, vaultName);

	const title = `Trashed ${nanoid(6)}`;
	const itemId = await seedLogin(page, title);

	await trashItem(page, title);

	await page.locator('a[href="/vaults/trash"]').click();
	await expect(page).toHaveURL(/\/vaults\/trash$/);
	const restore = page.locator(
		`[data-testid="trash-restore-button"][data-item-id="${itemId}"]`,
	);
	await expect(restore).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await restore.click();
	await expect(
		toastWithText(page, uiText("item_restored", { title, vault: vaultName })),
	).toBeVisible();
	await expect(restore).toHaveCount(0);

	await openVault(page, vaultId);
	await expect(itemRow(page, title)).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});

	await openItem(page, title);
	// The message comes once the Trash has it. Navigating before would race the write.
	await trashItem(page, title);

	await page.locator('a[href="/vaults/trash"]').click();
	await expect(page).toHaveURL(/\/vaults\/trash$/);
	const deleteForever = page.locator(
		`[data-testid="trash-delete-button"][data-item-id="${itemId}"]`,
	);
	await expect(deleteForever).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await deleteForever.click();
	await page
		.getByRole("alertdialog")
		.getByRole("button", {
			name: uiText("delete_for_good"),
		})
		.click();
	await expect(toastWithText(page, uiText("deleted_for_good"))).toBeVisible();
	await expect(deleteForever).toHaveCount(0);

	await openVault(page, vaultId);
	await expect(itemRow(page, title)).toHaveCount(0);
});

test("an item moves to another vault through the detail menu", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	const targetName = `Move target ${nanoid(6)}`;
	const targetVaultId = await createVault(page, targetName);
	const sourceVaultId = await createVault(page, `Move source ${nanoid(6)}`);

	const title = `Moving ${nanoid(6)}`;
	await seedLogin(page, title);

	await moveItem(page, title, { id: targetVaultId, name: targetName });
	await expect(
		toastWithText(page, uiText("item_moved", { title, vault: targetName })),
	).toBeVisible();

	await openVault(page, sourceVaultId);
	await expect(itemRow(page, title)).toHaveCount(0);
});

test("the short form of a Vault leads to it, and with a word to an Item in it", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	const suffix = nanoid(6);
	const shortForm = `Q${Math.floor(Math.random() * 9000 + 1000)}`;
	const vaultName = `Lindenhof ${suffix}`;
	const vaultId = await createVault(page, vaultName, { shortForm });
	const title = `Basic Auth ${suffix}`;
	await seedLogin(page, title);
	await createVault(page, `Other ${suffix}`);
	const elsewhere = `Basic Fit ${suffix}`;
	await seedLogin(page, elsewhere);
	await openAllItems(page);

	const search = searchField(page);
	await search.fill(`${shortForm.toLowerCase()} basic`);
	await expect(itemRow(page, title)).toBeVisible();
	await expect(itemRow(page, elsewhere)).toHaveCount(0);

	await search.fill(shortForm.toLowerCase());
	await expect(page.getByTestId("short-form")).toHaveText(shortForm);
	await search.press("Enter");
	await page.waitForURL(`**/vaults/${vaultId}`);
});

test("what somebody has used moves up the next time they come to the list", async ({
	page,
	context,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await context.grantPermissions(["clipboard-read", "clipboard-write"]);
	await signIn(page, user);
	const vaultId = await createVault(page, `Used ${nanoid(6)}`);
	const suffix = nanoid(6);
	const titles = ["Alpha", "Bravo", "Mike", "Tango", "Zulu"].map(
		(name) => `${name} ${suffix}`,
	);
	for (const title of titles) await seedLogin(page, title);
	await closeItem(page);
	await expect.poll(() => itemRowTitles(page)).toEqual(titles);

	const [alpha, bravo, mike, tango, zulu] = titles as [
		string,
		string,
		string,
		string,
		string,
	];
	await openItem(page, tango);
	await detailRow(itemCard(page), uiText("item_step_username"))
		.getByRole("button", {
			name: uiText("item_copy_step", { label: uiText("item_step_username") }),
		})
		.click();
	await closeItem(page);
	// Nothing jumps while somebody works with the list.
	expect(await itemRowTitles(page)).toEqual(titles);
	await openAllItems(page);
	await openVault(page, vaultId);
	await expect
		.poll(() => itemRowTitles(page))
		.toEqual([tango, alpha, bravo, mike, zulu]);
});

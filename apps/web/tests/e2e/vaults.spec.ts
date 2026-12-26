import type { Page } from "@playwright/test";
import { nanoid } from "nanoid";
import {
	expect,
	generateTestUser,
	signIn,
	signUp,
	signUpFromInvite,
	type TestUser,
	test,
} from "../fixtures/auth";
import { runE2eSql, sqlString } from "../fixtures/e2e-database";
import { uiText } from "../fixtures/messages";
import {
	GIF_PICTURE,
	PAGE_NAMED_PICTURE,
	PNG_PICTURE,
} from "../fixtures/pictures";
import { inviteMember, openTeamPage } from "../fixtures/team";
import {
	closeItem,
	closeVaultMembers,
	createItem,
	createVault,
	expectAllSent,
	itemRow,
	openItem,
	openVault,
	openVaultMembers,
	toastWithText,
	trashItem,
	VAULT_READY_TIMEOUT_MS,
	vaultNavLink,
} from "../fixtures/vault";

/**
 * Vault lifecycle: create, edit, delete, and the personal <-> shared
 * conversion, including the case the UI has to refuse.
 *
 * One signup for the whole file, on a throwaway context.
 */

/** One SRP handshake plus a vault and its assertions. */
const TEST_BUDGET_MS = 180000;

/** Two signs of a Vault, and the lucide class of the svg that each renders. */
const SHIELD_ICON = {
	label: uiText("sign_shield"),
	svgClass: "svg.lucide-shield",
};
const KEY_ICON = {
	label: uiText("sign_key"),
	svgClass: "svg.lucide-key-round",
};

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

async function openEditDialog(page: Page, vaultId: string) {
	await openVault(page, vaultId);
	await page
		.getByTestId("vault-detail-list")
		.getByRole("button", { name: uiText("item_edit"), exact: true })
		.click();
	const dialog = page.getByTestId("edit-vault-dialog");
	await expect(dialog).toBeVisible();
	return dialog;
}

/** The address of the picture in the column, once the browser has decoded it. */
async function shownPicture(page: Page, vaultId: string): Promise<string> {
	const picture = vaultNavLink(page, vaultId).locator("img");
	await expect(picture).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect
		.poll(() =>
			picture.evaluate((image) => (image as HTMLImageElement).naturalWidth),
		)
		.toBeGreaterThan(0);
	return (await picture.getAttribute("src")) ?? "";
}

test("a vault made without the server is there at once, and what goes into it arrives with it", async ({
	page,
	context,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await expectAllSent(page);
	await context.route("**/api/**", (route) => route.abort());

	const vaultId = await createVault(page, `Offline ${nanoid(6)}`);
	const waits = page.getByTestId("vault-status-pending");
	await expect(waits).toHaveText(uiText("vaults_detail_items_status_pending"));
	await expect(vaultNavLink(page, vaultId)).toBeVisible();
	const title = `Ticket ${nanoid(6)}`;
	await createItem(page, "login", (sheet) =>
		sheet.locator("#title").fill(title),
	);
	await closeItem(page);
	const row = itemRow(page, title);
	await expect(row.getByTestId("item-status-pending")).toBeVisible();

	await context.unroute("**/api/**");
	await expectAllSent(page);
	await expect(waits).toHaveCount(0, { timeout: VAULT_READY_TIMEOUT_MS });
	await expect(row).toBeVisible();
	await expect(row.getByTestId("item-status-pending")).toHaveCount(0);
});

test("a new vault appears in the column with the icon it was given", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);

	const name = `Created ${nanoid(6)}`;
	const vaultId = await createVault(page, name, {
		iconLabel: SHIELD_ICON.label,
	});

	const navLink = vaultNavLink(page, vaultId);
	await expect(navLink).toHaveAttribute("data-vault-name", name);
	await expect(navLink.locator(SHIELD_ICON.svgClass)).toBeVisible();
	await expect(page).toHaveURL(new RegExp(`/vaults/${vaultId}$`));
	// A brand-new vault holds nothing, and says so.
	await expect(page.getByText(uiText("vault_empty"))).toBeVisible();
});

test("editing a vault renames it and changes its icon everywhere", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);

	const name = `Before ${nanoid(6)}`;
	const renamed = `After ${nanoid(6)}`;
	const vaultId = await createVault(page, name, {
		iconLabel: SHIELD_ICON.label,
	});

	const dialog = await openEditDialog(page, vaultId);
	await expect(dialog.locator("#vault-name")).toHaveValue(name);
	await dialog.locator("#vault-name").fill(renamed);
	await dialog.getByRole("radio", { name: KEY_ICON.label }).click();
	await page.getByTestId("vault-save-button").click();

	await expect(dialog).toBeHidden();
	await expect(toastWithText(page, uiText("item_changes_saved"))).toBeVisible();

	const navLink = vaultNavLink(page, vaultId);
	await expect(navLink).toHaveAttribute("data-vault-name", renamed, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(navLink.locator(KEY_ICON.svgClass)).toBeVisible();
	await expect(navLink.locator(SHIELD_ICON.svgClass)).toHaveCount(0);
	// The vault header renders the same name and icon as the entry in the column.
	await expect(page.getByText(renamed).first()).toBeVisible();
});

test("a vault keeps its picture until it is replaced or removed", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	const vaultId = await createVault(page, `Pictured ${nanoid(6)}`, {
		iconLabel: SHIELD_ICON.label,
		picture: PNG_PICTURE,
	});
	const first = await shownPicture(page, vaultId);

	let dialog = await openEditDialog(page, vaultId);
	await dialog.locator('input[type="file"]').setInputFiles(GIF_PICTURE);
	await page.getByTestId("vault-save-button").click();
	await expect(dialog).toBeHidden();
	await expect(vaultNavLink(page, vaultId).locator("img")).not.toHaveAttribute(
		"src",
		first,
		{ timeout: VAULT_READY_TIMEOUT_MS },
	);
	const second = await shownPicture(page, vaultId);

	// A refused picture changes nothing, and the dialog stays open with the reason.
	dialog = await openEditDialog(page, vaultId);
	await dialog.locator("#vault-name").fill("Never applied");
	await dialog.locator('input[type="file"]').setInputFiles(PAGE_NAMED_PICTURE);
	await page.getByTestId("vault-save-button").click();
	await expect(
		toastWithText(page, uiText("error_image_refused")),
	).toBeVisible();
	await dialog
		.getByRole("button", { name: uiText("cancel"), exact: true })
		.click();
	expect(await shownPicture(page, vaultId)).toBe(second);
	await expect(vaultNavLink(page, vaultId)).not.toHaveAttribute(
		"data-vault-name",
		"Never applied",
	);

	dialog = await openEditDialog(page, vaultId);
	await dialog
		.getByRole("button", {
			name: uiText("picture_remove"),
		})
		.click();
	await page.getByTestId("vault-save-button").click();
	await expect(dialog).toBeHidden();
	await expect(vaultNavLink(page, vaultId).locator("img")).toHaveCount(0, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(
		vaultNavLink(page, vaultId).locator(SHIELD_ICON.svgClass),
	).toBeVisible();
});

test("a new vault stays when only its picture is refused, and the page says so", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	const vaultId = await createVault(page, `No picture ${nanoid(6)}`, {
		picture: PAGE_NAMED_PICTURE,
	});
	await expect(toastWithText(page, uiText("vault_no_picture"))).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(vaultNavLink(page, vaultId)).toBeVisible();
	await expect(vaultNavLink(page, vaultId).locator("img")).toHaveCount(0);
});

test("deleting a vault removes it from the column and leaves its route", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);

	const name = `Doomed ${nanoid(6)}`;
	const vaultId = await createVault(page, name);
	await expect(vaultNavLink(page, vaultId)).toBeVisible();
	const title = `Thrown away ${nanoid(6)}`;
	await createItem(page, "login", async (sheet) => {
		await sheet.locator("#title").fill(title);
	});
	await openItem(page, title);
	await trashItem(page, title);

	await page.getByTestId("vault-menu-button").click();
	await page.getByTestId("delete-vault-button").click();
	const dialog = page.getByTestId("delete-vault-question");
	await expect(dialog).toBeVisible();
	await expect(dialog).toContainText(name);
	await expect(dialog).toContainText(uiText("vault_delete_only_trash_one"));
	await page.getByTestId("delete-vault-confirm").click();

	await expect(dialog).toBeHidden();
	await expect(
		toastWithText(page, uiText("vault_will_be_deleted", { vault: name })),
	).toBeVisible();
	await expect(vaultNavLink(page, vaultId)).toHaveCount(0, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	// Deleting the vault you are looking at falls back to All Objects.
	await page.waitForURL("**/vaults");
});

test("a personal vault becomes shared and can be made private again", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);

	const name = `Convertible ${nanoid(6)}`;
	const vaultId = await createVault(page, name);

	await page.getByTestId("vault-menu-button").click();
	await expect(page.getByTestId("make-private-button")).toHaveCount(0);
	await page.getByTestId("make-shared-button").click();
	const sharedDialog = page.getByTestId("make-shared-dialog");
	await expect(sharedDialog).toBeVisible();
	await page.getByTestId("make-shared-confirm-button").click();

	// Whoever lets others in wants to choose them next.
	await expect(sharedDialog).toBeHidden();
	await expect(page.getByTestId("members-dialog")).toBeVisible();
	await closeVaultMembers(page);

	// A shared vault offers the reverse conversion and no longer offers its own.
	await page.getByTestId("vault-menu-button").click();
	await expect(page.getByTestId("make-shared-button")).toHaveCount(0);
	await expect(page.getByTestId("make-private-button")).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await page.getByTestId("make-private-button").click();
	const privateDialog = page.getByTestId("make-private-dialog");
	await expect(privateDialog).toBeVisible();
	await page.getByTestId("make-private-confirm-button").click();

	await expect(
		toastWithText(page, uiText("vault_unshared", { vault: name })),
	).toBeVisible();
	await expect(privateDialog).toBeHidden();

	// The round trip is complete only if the vault is offerable as shared again,
	// and the items list still belongs to the same vault.
	await openVault(page, vaultId);
	await page.getByTestId("vault-menu-button").click();
	await expect(page.getByTestId("make-shared-button")).toBeVisible();
	await expect(page.getByTestId("make-private-button")).toHaveCount(0);
});

test("a shared vault with a second member cannot be made private", async ({
	page,
	browser,
}) => {
	// A second account is the only way to give a vault two members, and it costs
	// a second full signup - the one place in these three specs that pays for it.
	test.setTimeout(420000);
	await signIn(page, user);

	const vaultName = `Two members ${nanoid(6)}`;
	const vaultId = await createVault(page, vaultName, { type: "team" });

	let invitee = generateTestUser();
	await openTeamPage(page);
	const inviteUrl = await inviteMember(page, invitee.email);

	const inviteeContext = await browser.newContext();
	try {
		const inviteePage = await inviteeContext.newPage();
		invitee = await signUpFromInvite(inviteePage, inviteUrl, invitee);
	} finally {
		await inviteeContext.close();
	}

	await openVault(page, vaultId);
	const membersDialog = await openVaultMembers(page);
	await expect(membersDialog.getByTestId("member-row")).toHaveCount(1);
	await membersDialog
		.locator(
			`[data-testid="missing-member"][data-member-email="${invitee.email}"]`,
		)
		.getByRole("button", { name: uiText("members_add"), exact: true })
		.click();
	const firstName = invitee.name.split(" ")[0] ?? "";
	await expect(
		toastWithText(
			page,
			uiText("access_given_one", { people: firstName, vaults: vaultName }),
		),
	).toBeVisible();
	await expect(membersDialog.getByTestId("member-row")).toHaveCount(2, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await closeVaultMembers(page);
	// Who sees the Vault stands below its name.
	await expect(page.getByTestId("vault-detail-list")).toContainText(firstName);

	await page.getByTestId("vault-menu-button").click();
	await expect(page.getByTestId("vault-members-button")).toBeVisible();
	await expect(page.getByTestId("make-private-button")).toHaveCount(0);
	await page.keyboard.press("Escape");

	// A star belongs to whoever set it.
	const title = `Starred ${nanoid(6)}`;
	const itemId = await createItem(page, "login", (sheet) =>
		sheet.locator("#title").fill(title),
	);
	const star = (from: Page) => from.getByTestId("item-favorite-button");
	await star(page).click();
	await expect(star(page)).toHaveAttribute("aria-pressed", "true");
	await expect
		.poll(() =>
			runE2eSql(
				`COPY (SELECT count(*) FROM item_favorite WHERE item_id = '${sqlString(itemId)}') TO STDOUT`,
			),
		)
		.toBe("1");

	const other = await browser.newContext();
	try {
		const inviteePage = await other.newPage();
		await signIn(inviteePage, invitee);
		await openVault(inviteePage, vaultId);
		await openItem(inviteePage, title);
		await expect(star(inviteePage)).toHaveAttribute("aria-pressed", "false");
	} finally {
		await other.close();
	}
});

import type { Browser, Page } from "@playwright/test";
import { nanoid } from "nanoid";
import {
	expect,
	generateTestUser,
	signIn,
	signUp,
	type TestUser,
	test,
} from "../fixtures/auth";
import { activateTeamPlan } from "../fixtures/billing";
import { uiText } from "../fixtures/messages";
import { PAGE_NAMED_PICTURE, PNG_PICTURE } from "../fixtures/pictures";
import {
	confirmRecipientFingerprint,
	inviteMember,
	memberRow,
	openInviteLink,
	openTeamPage,
	openTeamTab,
	readOwnFingerprint,
	signUpFromInvite,
} from "../fixtures/team";
import {
	createItem,
	createVault,
	gotoRoute,
	itemRow,
	openItem,
	openVault,
	reloadRoute,
	toastWithText,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

/**
 * Teams end to end: the team a signup creates, its invitations, Vault-only
 * member removal, and the three ways a member stops being one - removed by an
 * owner, leaving, or deleting the account - with the new Vault key that follows.
 *
 * The owner signs up once for the whole file, on a throwaway context, and its
 * team is put on an active Team plan (see `../fixtures/billing`) because
 * `assert_team_management_entitlement` refuses every invitation on Free.
 *
 * Four tests below pay for further signups, and there is no way around
 * it: `send_invitation` refuses any address whose user already has a `team_id`
 * and every signup creates a team, so a second team member can only ever be
 * minted by signing up through the invitation link. Removing a member and
 * leaving a team each consume that member permanently (both hand them a fresh
 * personal team), and the pending-invitation surface needs an account that
 * signed up *outside* the invitation - so the four cannot share one account.
 */

// Every test accumulates members, vaults and invitations on the one owner team,
// so a failure has to stop the ones that assert over that accumulated state.
test.describe.configure({ mode: "serial" });

/** One SRP handshake plus a vault, an invitation and its assertions. */
const TEST_BUDGET_MS = 240000;

/** A second full signup, plus a client-side key rotation over a shared vault. */
const SECOND_ACCOUNT_BUDGET_MS = 480000;

/**
 * A per-test invitee address, lowercase on purpose: signup lowercases the
 * address it stores while `send_invitation` stores the one it was given as-is,
 * and `get_pending_invitations` matches the two with `=`.
 */
function inviteeAddress(): string {
	return `e2e-invitee-${nanoid(8).toLowerCase()}@test.bittery.com`;
}

let owner: TestUser;
const fingerprints = new Map<string, string>();

async function verifyRecipientPrompt(page: Page, email: string) {
	const dialog = page.getByRole("dialog", {
		name: uiText("recipient_key_verify_title"),
		exact: true,
	});
	await expect(dialog).toBeVisible();
	const fingerprint = fingerprints.get(email);
	if (!fingerprint)
		throw new Error(`No independently obtained fingerprint for ${email}`);
	await dialog
		.getByLabel(uiText("recipient_key_fingerprint_label"))
		.fill(`BVK1-${"0".repeat(64)}`);
	await dialog
		.getByRole("button", { name: uiText("recipient_key_verify_action") })
		.click();
	await expect(dialog.getByRole("alert")).toHaveText(
		uiText("recipient_key_mismatch"),
	);
	await confirmRecipientFingerprint(page, fingerprint);
}

test.beforeAll(async ({ browser }) => {
	test.setTimeout(300000);
	const context = await browser.newContext();
	try {
		// The Team plan's signup step is the product's only "create a team" form:
		// it is what names the team the new account owns.
		const ownerPage = await context.newPage();
		owner = await signUp(ownerPage, generateTestUser(), {
			plan: "team",
		});
		fingerprints.set(owner.email, await readOwnFingerprint(ownerPage));
	} finally {
		await context.close();
	}
	activateTeamPlan(owner.email);
});

/**
 * A shared vault for a team member to be added to.
 */
async function createSharedVault(page: Page): Promise<string> {
	// Exercise sharing independently of the separate personal-to-team conversion flow.
	return createVault(page, `Team vault ${nanoid(6)}`, { type: "team" });
}

/** Add a login and optionally an Attachment, exercising both rotation manifests. */
async function populateSharedVault(
	page: Page,
	vaultLabel: string,
	attachmentName?: string,
): Promise<{ itemTitle: string; attachmentContents?: string }> {
	const itemTitle = `${vaultLabel} login ${nanoid(6)}`;
	await createItem(page, "login", async (sheet) => {
		await sheet.locator("#title").fill(itemTitle);
		await sheet.locator("#username").fill(`${vaultLabel.toLowerCase()}-user`);
		await sheet.locator("#password").fill(`secret-${nanoid(10)}`);
	});

	if (attachmentName) {
		const attachmentContents = `rotation attachment ${nanoid(12)}`;
		const pane = page.getByTestId("item-detail-pane");
		const choosingFile = page.waitForEvent("filechooser");
		await pane
			.getByRole("button", {
				name: uiText("vaults_detail_items_attachments_action_attach_file"),
				exact: true,
			})
			.click();
		await (await choosingFile).setFiles({
			name: attachmentName,
			mimeType: "text/plain",
			buffer: Buffer.from(attachmentContents),
		});
		await pane
			.getByRole("button", {
				name: uiText("vaults_detail_items_attachments_action_upload"),
			})
			.click();
		await expect(
			toastWithText(
				page,
				uiText("vaults_detail_items_attachments_toast_uploaded"),
			),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		await expect(pane.getByText(attachmentName, { exact: true })).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		return { itemTitle, attachmentContents };
	}

	return { itemTitle };
}

/** Download and compare plaintext bytes, proving the rotated envelope still opens. */
async function expectAttachmentDownload(
	page: Page,
	attachmentName: string,
	expectedContents: string,
): Promise<void> {
	const downloaded = page.evaluate(() => {
		return new Promise<{ bytes: number[]; fileName: string }>((resolve) => {
			const original = URL.createObjectURL;
			URL.createObjectURL = (source) => {
				if (!(source instanceof Blob)) return original(source);
				const blob = source;
				const bytes = blob.arrayBuffer();
				const listener = (event: MouseEvent) => {
					const anchor = (event.target as Element | null)?.closest(
						"a[download]",
					);
					if (!anchor) return;
					document.removeEventListener("click", listener, true);
					URL.createObjectURL = original;
					void bytes.then((buffer) => {
						resolve({
							bytes: Array.from(new Uint8Array(buffer)),
							fileName: (anchor as HTMLAnchorElement).download,
						});
					});
				};
				document.addEventListener("click", listener, true);
				return original(blob);
			};
		});
	});
	const downloadButton = page
		.getByTestId("item-detail-pane")
		.getByRole("button", {
			name: uiText("vaults_detail_items_attachments_action_download"),
		});
	await expect(downloadButton).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await downloadButton.click();
	let timeout: ReturnType<typeof setTimeout> | undefined;
	let result: Awaited<typeof downloaded>;
	try {
		result = await Promise.race([
			downloaded,
			new Promise<never>((_, reject) => {
				timeout = setTimeout(
					() => reject(new Error("Attachment download did not start")),
					20000,
				);
			}),
		]);
	} finally {
		clearTimeout(timeout);
	}
	expect(result.fileName).toBe(attachmentName);
	expect(Buffer.from(result.bytes).toString("utf8")).toBe(expectedContents);
}

/** Open the members dialog of the vault the page is showing. */
async function openVaultMembers(page: Page) {
	await page.getByTestId("vault-menu-button").click();
	await page
		.getByRole("menuitem", {
			name: uiText("vaults_detail_tab_members"),
			exact: true,
		})
		.click();
	const dialog = page.getByRole("dialog", {
		name: uiText("vaults_nav_members_dialog_title"),
	});
	await expect(dialog).toBeVisible();
	return dialog;
}

/** Grant a team member access to the vault the members dialog belongs to. */
async function addVaultMember(
	page: Page,
	email: string,
	membersAfter = 2,
): Promise<void> {
	const success = toastWithText(
		page,
		uiText("vaults_add_member_dialog_toast_member_added"),
	);
	// The message of an earlier addition would pass for this one.
	await expect(success).toHaveCount(0, { timeout: VAULT_READY_TIMEOUT_MS });
	const membersDialog = await openVaultMembers(page);
	await membersDialog
		.getByRole("button", { name: uiText("vaults_add_member_dialog_trigger") })
		.click();
	const addDialog = page.getByRole("dialog", {
		name: uiText("vaults_add_member_dialog_title"),
	});
	await expect(addDialog.getByText(email)).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await addDialog
		.getByText(email, { exact: true })
		.locator("xpath=../..")
		.getByRole("button", {
			name: uiText("vaults_add_member_dialog_action_add"),
			exact: true,
		})
		.click();
	const verification = page.getByRole("dialog", {
		name: uiText("recipient_key_verify_title"),
		exact: true,
	});
	await expect(verification.or(success)).toBeVisible();
	if (await verification.isVisible()) await verifyRecipientPrompt(page, email);
	await expect(success).toBeVisible();
	await page.keyboard.press("Escape");
	await expect(addDialog).toBeHidden();
	await expect(membersDialog.getByTestId("member-row")).toHaveCount(
		membersAfter,
		{
			timeout: VAULT_READY_TIMEOUT_MS,
		},
	);
}

/** The Vault on the page is due for a new key, or it is not. */
async function expectKeyDue(page: Page, due: boolean): Promise<void> {
	await expect(page.getByTestId("vault-key-notice")).toHaveCount(due ? 1 : 0, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
}

/** Replace the key of the Vault on the page, verifying these members on the way. */
async function replaceVaultKey(
	page: Page,
	unverified: string[] = [],
): Promise<void> {
	await page
		.getByTestId("vault-key-notice")
		.getByRole("button", { name: uiText("vault_key_notice_action_replace") })
		.click();
	for (const email of unverified) await verifyRecipientPrompt(page, email);
	await expect(
		toastWithText(page, uiText("vault_key_notice_toast_replaced")),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await expectKeyDue(page, false);
}

async function deleteAccount(page: Page, email: string): Promise<void> {
	const trigger = page.getByRole("button", {
		name: uiText("settings_delete_account_dialog_trigger"),
	});
	await gotoRoute(
		page,
		"/settings",
		page.getByRole("tab", { name: uiText("settings_tab_general") }),
	);
	await page.getByRole("tab", { name: uiText("settings_tab_general") }).click();
	await trigger.click();
	const dialog = page.getByTestId("delete-account-dialog");
	await dialog.locator("#confirmEmail").fill(email);
	await dialog
		.locator("#confirmText")
		.fill(uiText("settings_delete_account_dialog_confirm_phrase"));
	await dialog.getByTestId("delete-account-confirm").click();
	await page.waitForURL("**/login", { timeout: VAULT_READY_TIMEOUT_MS });
}

/** Sign a second account up through an invitation and hand back its page. */
async function joinTeamThroughInvite(
	page: Page,
	browser: Browser,
): Promise<{
	invitee: TestUser;
	memberPage: Page;
	close: () => Promise<void>;
}> {
	let invitee = generateTestUser();
	await openTeamPage(page);
	const inviteUrl = await inviteMember(page, invitee.email);

	const context = await browser.newContext();
	const memberPage = await context.newPage();
	invitee = await signUpFromInvite(memberPage, inviteUrl, invitee);
	fingerprints.set(invitee.email, await readOwnFingerprint(memberPage));
	return { invitee, memberPage, close: () => context.close() };
}

test("the Team plan signup names the team the new account owns", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, owner);
	await openTeamPage(page);

	await expect(
		page.getByRole("heading", { name: owner.organizationName }),
	).toBeVisible();
	await expect(
		page.getByText(
			uiText("team_page_hero_member_count_created_by_single", {
				count: 1,
				ownerName: owner.name,
			}),
		),
	).toBeVisible();
	// A solo team is still a team: one member, and that member is the owner.
	await expect(page.getByTestId("member-row")).toHaveCount(1);
	const row = memberRow(page, owner.email);
	await expect(row).toContainText(owner.name);
	await expect(row).toContainText(uiText("team_members_badge_you"));
	await expect(row).toContainText(uiText("team_role_owner"));
	await expect(
		page.getByRole("button", { name: uiText("team_invite_dialog_trigger") }),
	).toBeVisible();

	await openTeamTab(page, "team_page_tab_invitations");
	await expect(
		page.getByText(uiText("team_invitations_empty_title")),
	).toBeVisible();
});

test("the owner sets and removes the picture of the team", async ({ page }) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, owner);
	await openTeamPage(page);
	await openTeamTab(page, "team_page_tab_settings");
	const input = page.getByTestId("team-avatar-input");
	const picture = page.getByRole("img", {
		name: owner.organizationName,
		exact: true,
	});
	await expect(input).toBeAttached({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect(picture).toHaveCount(0);

	await input.setInputFiles(PAGE_NAMED_PICTURE);
	await expect(
		toastWithText(page, uiText("team_settings_toast_avatar_upload_failed")),
	).toBeVisible();
	await expect(picture).toHaveCount(0);

	// The page shows the picture in its header and in the settings card.
	await input.setInputFiles(PNG_PICTURE);
	await expect(
		toastWithText(page, uiText("team_settings_toast_avatar_updated")),
	).toBeVisible();
	await expect(picture).toHaveCount(2);

	await page
		.getByRole("button", {
			name: uiText("team_settings_avatar_button_remove"),
			exact: true,
		})
		.click();
	await expect(
		toastWithText(page, uiText("team_settings_toast_avatar_removed")),
	).toBeVisible();
	await expect(picture).toHaveCount(0);
});

test("a new recipient invitation publishes one link and a pending Team entry", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, owner);
	await openTeamPage(page);
	const email = inviteeAddress();
	const link = await inviteMember(page, email, "member");
	expect(new URL(link).pathname).toMatch(/^\/invite\/[^/]+$/);
	await openTeamPage(page);
	await openTeamTab(page, "team_page_tab_invitations");
	const invitations = page.getByRole("tabpanel");
	await expect(invitations.getByText(email)).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(
		invitations.getByText(uiText("team_invitations_status_pending"), {
			exact: true,
		}),
	).toBeVisible();
	// The tests below share this Team and expect only their own invitations.
	await invitations
		.getByRole("button", { name: uiText("team_invitations_action_cancel") })
		.click();
	await expect(
		toastWithText(page, uiText("team_invitations_toast_cancelled")),
	).toBeVisible();
	await expect(
		page.getByText(uiText("team_invitations_empty_title")),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
});

test("an invitation can be resent for a fresh link and then cancelled", async ({
	page,
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, owner);
	await openTeamPage(page);

	const inviteeEmail = inviteeAddress();
	const firstLink = await inviteMember(page, inviteeEmail, "admin");

	// Reloaded because the invitation list was already fetched when the page
	// loaded and `invalidateTeam` never matches it - see the product bug
	// reported for this step.
	await openTeamPage(page);
	await openTeamTab(page, "team_page_tab_invitations");
	// Scoped to the open tab panel: the sidebar has its own "Admin" link, and the
	// tab heading reads "Pending Invitations".
	const invitations = page.getByRole("tabpanel");
	await expect(invitations.getByText(inviteeEmail)).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(
		invitations.getByText(uiText("team_invitations_status_pending"), {
			exact: true,
		}),
	).toBeVisible();
	await expect(
		invitations.getByText(uiText("team_role_admin"), { exact: true }),
	).toBeVisible();

	// Give the invite view its own browser profile and Session. A second tab of
	// this profile would replace the admin page's Server Session when it unlocks.
	// The full navigation still starts this view's Runtime locked, so its owner
	// must Quick Unlock before the authenticated actions become available.
	const inviteContext = await browser.newContext();
	try {
		const inviteView = await inviteContext.newPage();
		await signIn(inviteView, owner);
		await inviteView.goto(firstLink);
		const unlock = inviteView.getByRole("button", {
			name: "Unlock Vault",
			exact: true,
		});
		await expect(unlock).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		await inviteView.locator("#password").fill(owner.password);
		await unlock.click();
		await expect(
			inviteView.getByRole("heading", {
				name: uiText("auth_invite_header_title"),
			}),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		await expect(
			inviteView.getByText(owner.organizationName).first(),
		).toBeVisible();
		await expect(
			inviteView.getByRole("button", {
				name: uiText("auth_invite_action_accept"),
			}),
		).toBeVisible();
		await expect(
			inviteView.getByRole("button", {
				name: uiText("auth_invite_action_decline"),
			}),
		).toBeVisible();
	} finally {
		await inviteContext.close();
	}

	await openTeamPage(page);
	await openTeamTab(page, "team_page_tab_invitations");
	await page
		.getByRole("button", { name: uiText("team_invitations_action_resend") })
		.click();
	await expect(
		toastWithText(page, uiText("team_invitations_toast_resent")),
	).toBeVisible();
	await expect(
		page.getByText(uiText("team_invitations_resend_link_title")),
	).toBeVisible();

	// Resending rotates the token, so the new link is a different URL and the
	// old one no longer resolves to anything.
	// The new link sits in the paragraph right after the hint; neither carries a
	// testid, and the hint is the only text that anchors the block.
	const secondLink = (
		await page
			.locator("p")
			.filter({ hasText: uiText("team_invitations_resend_link_hint") })
			.locator("xpath=following-sibling::p[1]")
			.innerText()
	).trim();
	expect(secondLink).not.toBe(firstLink);

	const stale = await browser.newContext();
	try {
		const view = await stale.newPage();
		await openInviteLink(
			view,
			firstLink,
			view.getByRole("heading", {
				name: uiText("auth_invite_not_found_title"),
			}),
		);
		// The replacement link is live and offers a signed-out visitor a signup.
		await openInviteLink(view, secondLink, view.getByTestId("signup-form"));
		await expect(view.getByTestId("signup-form").locator("#email")).toHaveValue(
			inviteeEmail,
		);
	} finally {
		await stale.close();
	}

	await page
		.getByRole("button", { name: uiText("team_invitations_action_cancel") })
		.click();
	await expect(
		toastWithText(page, uiText("team_invitations_toast_cancelled")),
	).toBeVisible();

	// Reloading also verifies that cancellation survived beyond the query cache.
	await openTeamPage(page);
	await openTeamTab(page, "team_page_tab_invitations");
	await expect(
		page.getByText(uiText("team_invitations_empty_title")),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });

	const cancelled = await browser.newContext();
	try {
		const view = await cancelled.newPage();
		await openInviteLink(
			view,
			secondLink,
			view.getByRole("heading", {
				name: uiText("auth_invite_not_found_title"),
			}),
		);
	} finally {
		await cancelled.close();
	}
});

test("removing a Vault member ends access and replaces the key", async ({
	page,
	browser,
}) => {
	test.setTimeout(SECOND_ACCOUNT_BUDGET_MS);
	await signIn(page, owner);
	const vaultId = await createSharedVault(page);
	const attachmentName = `vault-removal-${nanoid(6)}.txt`;
	const { itemTitle, attachmentContents } = await populateSharedVault(
		page,
		"Vault removal",
		attachmentName,
	);
	if (!attachmentContents) {
		throw new Error("Attachment fixture did not return its plaintext");
	}

	const joined = await joinTeamThroughInvite(page, browser);
	try {
		await openVault(page, vaultId);
		await addVaultMember(page, joined.invitee.email);
		await page.keyboard.press("Escape");

		// Establish that the member can decrypt the Vault's Item before the owner
		// removes only this Vault grant. The owner's successful upload above and
		// exact download below cover the Attachment ciphertext on both sides of the
		// rotation.
		await openVault(joined.memberPage, vaultId);
		await openItem(joined.memberPage, itemTitle);
		await expect(
			joined.memberPage.getByRole("heading", { name: itemTitle }),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		await expectAttachmentDownload(
			joined.memberPage,
			attachmentName,
			attachmentContents,
		);

		await openVault(page, vaultId);
		const membersDialog = await openVaultMembers(page);
		await memberRow(page, joined.invitee.email)
			.getByRole("button", {
				name: uiText("vaults_member_list_remove_dialog_title"),
			})
			.click();
		const confirm = page.getByRole("alertdialog");
		await expect(confirm).toContainText(
			uiText("vaults_member_list_remove_dialog_description", {
				name: joined.invitee.name,
			}),
		);
		await expect(confirm).toContainText(
			uiText("vaults_member_list_remove_dialog_rotation_notice"),
		);
		await confirm
			.getByRole("button", {
				name: uiText("vaults_member_list_remove_dialog_action_confirm"),
			})
			.click();
		await expect(
			toastWithText(page, uiText("vaults_member_list_toast_member_removed")),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		await expect(membersDialog.getByTestId("member-row")).toHaveCount(1, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await page.keyboard.press("Escape");

		// A new document discards everything in memory, so these assertions prove that
		// the new key and Attachment envelope on the Server open the content.
		await reloadRoute(
			page,
			`/vaults/${vaultId}`,
			owner.password,
			page.getByTestId("vault-detail-list"),
		);
		await expectKeyDue(page, false);
		await openItem(page, itemTitle);
		await expectAttachmentDownload(page, attachmentName, attachmentContents);

		// Vault-only removal keeps team membership but evicts the inaccessible
		// Vault from the removed member's authoritative client state.
		await reloadRoute(
			joined.memberPage,
			"/vaults",
			joined.invitee.password,
			joined.memberPage.getByTestId("new-vault-button"),
		);
		await expect(
			joined.memberPage.locator(`a[href="/vaults/${vaultId}"]`),
		).toHaveCount(0);
		await openTeamPage(joined.memberPage);
		await expect(memberRow(joined.memberPage, owner.email)).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
	} finally {
		await joined.close();
	}
});

test("removing a Team member replaces the keys of every shared Vault", async ({
	page,
	browser,
}) => {
	// Pays for one second signup: the only way onto someone else's team.
	test.setTimeout(SECOND_ACCOUNT_BUDGET_MS);
	await signIn(page, owner);
	const firstVaultId = await createSharedVault(page);
	const attachmentName = `departure-${nanoid(6)}.txt`;
	const {
		itemTitle: firstItemTitle,
		attachmentContents: firstAttachmentContents,
	} = await populateSharedVault(page, "First", attachmentName);
	if (!firstAttachmentContents) {
		throw new Error("Attachment fixture did not return its plaintext");
	}
	const secondVaultId = await createSharedVault(page);
	const { itemTitle: secondItemTitle } = await populateSharedVault(
		page,
		"Second",
	);

	const joined = await joinTeamThroughInvite(page, browser);
	try {
		// The invitation is accepted during signup, so the member is in the Team already.
		await openTeamPage(joined.memberPage);
		await expect(memberRow(joined.memberPage, owner.email)).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});

		// The page keeps what it read for a minute, so a new Member shows after a reload.
		await reloadRoute(
			page,
			"/team",
			owner.password,
			memberRow(page, joined.invitee.email),
		);
		const row = memberRow(page, joined.invitee.email);
		await expect(row).toContainText(joined.invitee.name);
		await expect(row).toContainText(uiText("team_role_member"));

		await openVault(page, firstVaultId);
		await addVaultMember(page, joined.invitee.email);

		// Vault roles are the only roles the product lets an owner change.
		const vaultRow = memberRow(page, joined.invitee.email);
		const roleSelect = vaultRow.getByTestId("member-role-select");
		await expect(roleSelect).toContainText(uiText("vaults_common_role_member"));
		await roleSelect.click();
		await page
			.getByRole("option", { name: uiText("vaults_common_role_read_only") })
			.click();
		await expect(
			toastWithText(page, uiText("vaults_member_list_toast_role_updated")),
		).toBeVisible();
		await expect(roleSelect).toContainText(
			uiText("vaults_common_role_read_only"),
			{ timeout: VAULT_READY_TIMEOUT_MS },
		);
		await page.keyboard.press("Escape");
		await openVault(page, secondVaultId);
		await addVaultMember(page, joined.invitee.email);
		await page.keyboard.press("Escape");

		// Both Vault grants are visible to the member before departure, including
		// the Vault whose rotation manifest contains an Attachment key envelope.
		await gotoRoute(
			joined.memberPage,
			"/vaults",
			joined.memberPage.locator(`a[href="/vaults/${firstVaultId}"]`),
		);
		await expect(
			joined.memberPage.locator(`a[href="/vaults/${secondVaultId}"]`),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });

		// Ticket 113: the role change went through the Runtime's closed command and
		// reached the member's Replica through Sync. The read-only Vault offers no
		// new Item; the Vault they still hold as a member does.
		await joined.memberPage
			.locator(`a[href="/vaults/${firstVaultId}"]`)
			.first()
			.click();
		await expect(
			joined.memberPage.getByTestId("vault-detail-list"),
		).toHaveAttribute("data-vault-id", firstVaultId, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await expect(joined.memberPage.getByTestId("new-item-button")).toHaveCount(
			0,
			{ timeout: VAULT_READY_TIMEOUT_MS },
		);
		await openVault(joined.memberPage, secondVaultId);

		// The Server applies the first new key, but its answer is lost. Core asks again and
		// gets the stored result instead of replacing the key a second time.
		const finalized: string[] = [];
		await page.route(
			/\/vault-key-rotation-plans\/[^/]+\/finalize$/,
			async (route) => {
				finalized.push(new URL(route.request().url()).pathname);
				const response = await route.fetch();
				expect(response.ok()).toBe(true);
				if (finalized.length === 1) await route.abort("connectionreset");
				else await route.fulfill({ response });
			},
		);

		await openTeamPage(page);
		await memberRow(page, joined.invitee.email)
			.getByRole("button", { name: uiText("team_members_action_remove") })
			.click();
		const confirm = page.getByRole("alertdialog");
		await expect(confirm).toContainText(
			uiText("team_members_remove_dialog_description", {
				name: joined.invitee.name,
			}),
		);
		await confirm
			.getByRole("button", {
				name: uiText("team_members_remove_dialog_action_confirm"),
			})
			.click();

		await expect(
			toastWithText(page, uiText("team_members_toast_remove_success")),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		expect(finalized).toHaveLength(3);
		expect(new Set(finalized).size).toBe(2);

		await openVault(page, firstVaultId);
		await expectKeyDue(page, false);
		await expect(itemRow(page, firstItemTitle)).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});

		// Reloaded because the team queries are never invalidated - see the
		// product bug reported for this step.
		await openTeamPage(page);
		await expect(memberRow(page, joined.invitee.email)).toHaveCount(0, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await expect(memberRow(page, owner.email)).toBeVisible();

		// The rotation has to leave the owner's own copy of the vault key usable,
		// and the vault has to be theirs alone again.
		await openVault(page, firstVaultId);
		await openItem(page, firstItemTitle);
		await expect(page.getByText(attachmentName, { exact: true })).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await expectAttachmentDownload(
			page,
			attachmentName,
			firstAttachmentContents,
		);
		const remaining = await openVaultMembers(page);
		await expect(remaining.getByTestId("member-row")).toHaveCount(1, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await page.keyboard.press("Escape");
		await openVault(page, secondVaultId);
		await expectKeyDue(page, false);
		await expect(itemRow(page, secondItemTitle)).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});

		// The removal ended the member's Sessions. Unlocking signs in again, and the
		// Server then hands out neither Vault.
		await reloadRoute(
			joined.memberPage,
			"/vaults",
			joined.invitee.password,
			joined.memberPage.getByTestId("new-vault-button"),
		);
		for (const vaultId of [firstVaultId, secondVaultId])
			await expect(
				joined.memberPage.locator(`a[href="/vaults/${vaultId}"]`),
			).toHaveCount(0, { timeout: VAULT_READY_TIMEOUT_MS });
	} finally {
		await joined.close();
	}
});

test("leaving and deleting an account leave a Vault that asks its owner for a new key", async ({
	page,
	browser,
}) => {
	// Pays for two more signups: one member leaves, and one stays in the Vault and has
	// to be verified again on a device that never did.
	test.setTimeout(SECOND_ACCOUNT_BUDGET_MS * 2);
	await signIn(page, owner);
	const vaultId = await createSharedVault(page);
	const attachmentName = `team-leave-${nanoid(6)}.txt`;
	const { itemTitle, attachmentContents } = await populateSharedVault(
		page,
		"Team leave",
		attachmentName,
	);
	if (!attachmentContents) {
		throw new Error("Attachment fixture did not return its plaintext");
	}

	const leaving = await joinTeamThroughInvite(page, browser);
	const staying = await joinTeamThroughInvite(page, browser);
	const ownersOtherDevice = await browser.newContext();
	try {
		await openVault(page, vaultId);
		await addVaultMember(page, leaving.invitee.email, 2);
		await page.keyboard.press("Escape");
		await addVaultMember(page, staying.invitee.email, 3);
		await page.keyboard.press("Escape");

		const member = leaving.memberPage;
		await openVault(member, vaultId);
		await openItem(member, itemTitle);
		await expect(member.getByRole("heading", { name: itemTitle })).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await openTeamPage(member);
		await openTeamTab(member, "team_page_tab_settings");
		// The section heading and its trigger button carry the same copy.
		await expect(
			member.getByText(uiText("team_settings_danger_leave_title")).first(),
		).toBeVisible();
		// Only a non-owner is offered the exit; the owner gets deletion instead.
		await expect(
			member.getByRole("button", {
				name: uiText("team_delete_dialog_trigger"),
			}),
		).toHaveCount(0);

		// Leaving needs no keys of anybody else, so nothing has to be verified first.
		await member
			.getByRole("button", { name: uiText("team_leave_dialog_trigger") })
			.click();
		const confirm = member.getByRole("alertdialog");
		await expect(confirm).toContainText(owner.organizationName);
		await confirm
			.getByRole("button", {
				name: uiText("team_leave_dialog_action_confirm"),
			})
			.click();
		await expect(
			toastWithText(member, uiText("team_leave_dialog_toast_left")),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		await reloadRoute(
			member,
			"/vaults",
			leaving.invitee.password,
			member.getByTestId("new-vault-button"),
		);
		await expect(member.locator(`a[href="/vaults/${vaultId}"]`)).toHaveCount(
			0,
			{ timeout: VAULT_READY_TIMEOUT_MS },
		);

		// Only somebody who can replace the key is told about it.
		await openVault(staying.memberPage, vaultId);
		await expect(itemRow(staying.memberPage, itemTitle)).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await expectKeyDue(staying.memberPage, false);
		const memberNetwork = staying.memberPage.context();
		await memberNetwork.setOffline(true);
		const writtenOffline = `Written offline ${nanoid(6)}`;
		await createItem(staying.memberPage, "login", async (sheet) => {
			await sheet.locator("#title").fill(writtenOffline);
			await sheet.locator("#username").fill("under-the-old-key");
		});
		const other = await ownersOtherDevice.newPage();
		await signIn(other, owner);
		await openVault(other, vaultId);
		await expectKeyDue(other, true);
		await replaceVaultKey(other, [staying.invitee.email]);

		// It is sealed again under the new key before the owner can read it.
		await memberNetwork.setOffline(false);
		await expect(itemRow(other, writtenOffline)).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await openItem(other, writtenOffline);
		await expect(
			other.getByTestId("item-detail-pane").getByText("under-the-old-key"),
		).toBeVisible();
		await openItem(other, itemTitle);
		await expectAttachmentDownload(other, attachmentName, attachmentContents);

		// The remaining member reads the Vault under the new key.
		await reloadRoute(
			staying.memberPage,
			`/vaults/${vaultId}`,
			staying.invitee.password,
			staying.memberPage.getByTestId("vault-detail-list"),
		);
		await openItem(staying.memberPage, itemTitle);
		await expectAttachmentDownload(
			staying.memberPage,
			attachmentName,
			attachmentContents,
		);

		// Deleting the account needs no departure first and has the same effect.
		await deleteAccount(staying.memberPage, staying.invitee.email);
		await expectKeyDue(other, true);
		await replaceVaultKey(other);
		const membersDialog = await openVaultMembers(other);
		await expect(membersDialog.getByTestId("member-row")).toHaveCount(1, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
	} finally {
		await ownersOtherDevice.close();
		await leaving.close();
		await staying.close();
	}
});

test("a pending invitation reaches an account that signed up on its own", async ({
	page,
	browser,
}) => {
	// Pays for one second signup. It cannot be an invitation signup: this is the
	// only way an account can exist *and* still have an invitation outstanding.
	test.setTimeout(SECOND_ACCOUNT_BUDGET_MS);
	await signIn(page, owner);
	await openTeamPage(page);

	const invitee = { ...generateTestUser(), email: inviteeAddress() };
	await inviteMember(page, invitee.email);

	const context = await browser.newContext();
	try {
		const invitedPage = await context.newPage();
		await signUp(invitedPage, invitee);

		await gotoRoute(
			invitedPage,
			"/home",
			invitedPage.getByText(uiText("dashboard_pending_title")),
		);
		await expect(
			invitedPage.getByText(
				uiText("dashboard_pending_description_single", { count: 1 }),
			),
		).toBeVisible();
		await expect(
			invitedPage.getByText(owner.organizationName).first(),
		).toBeVisible();
		await expect(
			invitedPage.getByText(
				uiText("dashboard_pending_invited_by", { invitedBy: owner.name }),
			),
		).toBeVisible();

		// Accepting is refused: `accept_invitation_by_id` requires a null
		// `team_id`, and an ordinary signup has already created a team of one.
		// See the product gap called out in the step report.
		const accept = invitedPage.getByRole("button", {
			name: uiText("dashboard_pending_action_accept"),
		});
		await accept.click();
		await expect(
			invitedPage
				.locator("[data-sonner-toast]")
				.filter({ has: invitedPage.locator(".text-destructive") })
				.first(),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });

		// Declining is the only action that resolves the invitation.
		await invitedPage.getByTestId("invitation-decline-button").click();
		await expect(
			toastWithText(invitedPage, uiText("dashboard_pending_toast_declined")),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });

		await reloadRoute(
			invitedPage,
			"/home",
			invitee.password,
			invitedPage.getByTestId("user-menu"),
		);
		await expect(
			invitedPage.getByText(uiText("dashboard_pending_title")),
		).toHaveCount(0, { timeout: VAULT_READY_TIMEOUT_MS });
	} finally {
		await context.close();
	}

	// The owner's list no longer shows the invitation either, once the page reads it again.
	await reloadRoute(
		page,
		"/team",
		owner.password,
		page.getByRole("tab", { name: uiText("team_page_tab_members") }),
	);
	await openTeamTab(page, "team_page_tab_invitations");
	await expect(
		page.getByText(uiText("team_invitations_empty_title")),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
});

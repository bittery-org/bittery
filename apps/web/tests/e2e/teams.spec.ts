import type { Browser, Page } from "@playwright/test";
import { nanoid } from "nanoid";
import {
	expect,
	generateTestUser,
	openInvitedSignup,
	signIn,
	signUp,
	signUpFromInvite,
	type TestUser,
	test,
} from "../fixtures/auth";
import { uiText } from "../fixtures/messages";
import { PAGE_NAMED_PICTURE, PNG_PICTURE } from "../fixtures/pictures";
import {
	invitationRow,
	inviteMember,
	leaveTeam,
	memberRow,
	openInviteLink,
	openPerson,
	openTeamPage,
	personRow,
	withdrawInvitation,
} from "../fixtures/team";
import {
	attachFile,
	closeVaultMembers,
	createItem,
	createVault,
	fileButton,
	gotoRoute,
	itemCard,
	itemRow,
	openItem,
	openSetting,
	openVault,
	openVaultMembers,
	reloadRoute,
	returnToTab,
	settingsPage,
	toastWithText,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

/**
 * Teams end to end: the team a signup creates, its invitations, Vault-only
 * member removal, and the three ways a member stops being one - removed by an
 * owner, leaving, or deleting the account - with the new Vault key that follows.
 *
 * The owner signs up once for the whole file, on a throwaway context.
 *
 * Four tests below pay for further signups. Removing a member and leaving a team each
 * consume that member for good (both hand them a fresh personal team), and the
 * pending-invitation surface needs an account of another team - so the four cannot share
 * one account.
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

test.beforeAll(async ({ browser }) => {
	test.setTimeout(300000);
	const context = await browser.newContext();
	try {
		const ownerPage = await context.newPage();
		owner = await signUp(ownerPage, generateTestUser());
	} finally {
		await context.close();
	}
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
		await attachFile(page, attachmentName, Buffer.from(attachmentContents));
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
	const downloadButton = fileButton(page, attachmentName);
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

/** Grant a team member access to the vault the members dialog belongs to. */
async function addVaultMember(
	page: Page,
	email: string,
	membersAfter = 2,
): Promise<void> {
	const membersDialog = await openVaultMembers(page);
	const missing = membersDialog.locator(
		`[data-testid="missing-member"][data-member-email="${email}"]`,
	);
	await expect(missing).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await missing
		.getByRole("button", { name: uiText("members_add"), exact: true })
		.click();
	await expect(memberRow(page, email)).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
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

/** Say that the people whom this device does not know yet belong in the Vault on the page. */
async function confirmVaultMembers(page: Page, email: string): Promise<void> {
	const notice = page.getByTestId("vault-strangers-notice");
	await expect(notice).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	// Nobody can replace the key past the question.
	await expectKeyDue(page, false);
	await notice.getByRole("button", { name: uiText("members_look") }).click();
	const members = page.getByTestId("members-dialog");
	await expect(
		members.locator(`[data-member-email="${email.toLowerCase()}"]`),
	).toContainText(uiText("members_stranger"));
	await members
		.getByRole("button", { name: uiText("members_strangers_right") })
		.click();
	await expect(members.getByText(uiText("members_stranger"))).toHaveCount(0);
	await closeVaultMembers(page);
	await expect(notice).toHaveCount(0);
}

/** Replace the key of the Vault on the page. */
async function replaceVaultKey(page: Page): Promise<void> {
	await page
		.getByTestId("vault-key-notice")
		.getByRole("button", { name: uiText("vault_key_notice_action_replace") })
		.click();
	await expect(
		toastWithText(page, uiText("vault_key_notice_toast_replaced")),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await expectKeyDue(page, false);
}

async function deleteAccount(page: Page, user: TestUser): Promise<void> {
	await gotoRoute(page, "/settings", settingsPage(page));
	const card = await openSetting(page, "delete");
	await card.locator("#delete-password").fill(user.password);
	await card.getByTestId("delete-account-confirm").click();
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
	return { invitee, memberPage, close: () => context.close() };
}

test("the Team page shows its owner, and says that nobody else is here", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, owner);
	await openTeamPage(page);

	await expect(page.getByTestId("person-row")).toHaveCount(1);
	const row = personRow(page, owner.email);
	await expect(row).toContainText(`${owner.name} ${uiText("members_me")}`);
	await expect(row).toContainText(uiText("team_role_owner"));
	await expect(
		page.getByRole("heading", { name: uiText("team_alone") }),
	).toBeVisible();
	await expect(page.getByTestId("invite-button")).toHaveCount(1);
	await expect(page.getByTestId("invitation-row")).toHaveCount(0);

	// The owner cannot leave, so nothing offers it.
	await openPerson(page, owner.email);
	await expect(page.getByTestId("leave-team")).toHaveCount(0);
});

test("the owner sets and removes the picture of the Team", async ({ page }) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, owner);
	await openTeamPage(page);
	const row = page.getByTestId("team-row");
	const card = page.getByTestId("team-card");
	const input = page.getByTestId("team-picture-input");
	const saved = toastWithText(page, uiText("team_saved"));
	const save = card.getByRole("button", { name: uiText("save") });
	await expect(row).toContainText(owner.organizationName);
	await expect(row.locator("img")).toHaveCount(0);

	// What only has the name of a picture is refused by the Server, and the form stays.
	await row.getByRole("button").first().click();
	await input.setInputFiles(PAGE_NAMED_PICTURE);
	await save.click();
	await expect(
		toastWithText(page, uiText("error_image_refused")),
	).toBeVisible();
	await expect(card).toBeVisible();

	await card.getByRole("button", { name: uiText("picture_remove") }).click();
	await input.setInputFiles(PNG_PICTURE);
	await save.click();
	await expect(saved).toBeVisible();
	await expect(card).toBeHidden();
	await expect(row.locator("img")).toHaveCount(1);

	await row.getByRole("button").first().click();
	await card.getByRole("button", { name: uiText("picture_remove") }).click();
	await save.click();
	await expect(card).toBeHidden();
	await expect(row.locator("img")).toHaveCount(0);
});

test("whoever has the link of an invitation declines it without an Account", async ({
	page,
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, owner);
	await openTeamPage(page);
	const email = inviteeAddress();
	const link = await inviteMember(page, email, "member");
	expect(link).toMatch(/\/open#[a-z2-9-]{24}\/[\w-]{32}$/);
	const invitation = invitationRow(page, email);
	await expect(invitation).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect(invitation).toContainText(uiText("team_role_member"));

	const stranger = await browser.newContext();
	try {
		const view = await stranger.newPage();
		const paths: string[] = [];
		view.on("request", (request) => paths.push(request.url()));
		const decline = view.getByRole("button", {
			name: uiText("invite_decline"),
		});
		await openInviteLink(view, link, decline);
		await decline.click();
		await expect(
			view.getByRole("heading", { name: uiText("invite_declined_title") }),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		// A browser never sends what stands behind the `#`, and Bittery puts it into no path.
		const token = new URL(link).hash.slice(1);
		expect(paths.filter((url) => url.split("#")[0]?.includes(token))).toEqual(
			[],
		);
	} finally {
		await stranger.close();
	}
	await returnToTab(page);
	await expect(invitation).toContainText(uiText("invitation_declined"), {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	// The tests below share this Team and expect only their own invitations.
	await invitation.getByTestId("invitation-withdraw").click();
	await expect(invitation).toHaveCount(0, { timeout: VAULT_READY_TIMEOUT_MS });
});

test("an invitation can have a fresh link and is then withdrawn", async ({
	page,
	browser,
	context,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await context.grantPermissions(["clipboard-read", "clipboard-write"]);
	await signIn(page, owner);
	await openTeamPage(page);

	const inviteeEmail = inviteeAddress();
	const firstLink = await inviteMember(page, inviteeEmail, "admin");
	const invitation = invitationRow(page, inviteeEmail);
	await expect(invitation).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect(invitation).toContainText(uiText("team_role_admin"));

	// A new link rotates the token, so it is a different URL and the old one no longer resolves.
	await invitation.getByTestId("invitation-new-link").click();
	await expect(
		toastWithText(page, uiText("invitation_new_link_copied")),
	).toBeVisible();
	const secondLink = await page.evaluate(() => navigator.clipboard.readText());
	expect(secondLink).toMatch(/\/open#[a-z2-9-]{24}\/[\w-]{32}$/);
	expect(secondLink).not.toBe(firstLink);

	const stale = await browser.newContext();
	try {
		const view = await stale.newPage();
		await openInviteLink(
			view,
			firstLink,
			view.getByRole("heading", {
				name: uiText("invite_gone_title"),
			}),
		);
		// The replacement link is live and offers a signed-out visitor a signup.
		await openInvitedSignup(view, secondLink);
		await expect(view.getByText(inviteeEmail)).toBeVisible();
	} finally {
		await stale.close();
	}

	await withdrawInvitation(page, inviteeEmail);

	const cancelled = await browser.newContext();
	try {
		const view = await cancelled.newPage();
		await openInviteLink(
			view,
			secondLink,
			view.getByRole("heading", {
				name: uiText("invite_gone_title"),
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
		await closeVaultMembers(page);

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
			.getByTestId("member-role")
			.click();
		await page.getByTestId("member-remove").click();
		const confirm = page.getByTestId("remove-member-question");
		const name = joined.invitee.name.split(" ")[0] ?? "";
		// It ends at once, but whoever could read a password may still know it.
		await expect(confirm).toContainText(uiText("members_remove_at_once"));
		await expect(confirm).toContainText(
			uiText("members_could_see_one", { name }),
		);
		await confirm
			.getByRole("button", { name: uiText("members_remove", { name }) })
			.click();
		await expect(confirm).toBeHidden({ timeout: VAULT_READY_TIMEOUT_MS });
		await expect(membersDialog.getByTestId("member-row")).toHaveCount(1, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await closeVaultMembers(page);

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
		await expect(personRow(joined.memberPage, owner.email)).toBeVisible({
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
		await expect(personRow(joined.memberPage, owner.email)).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});

		// The Team page was open all the time, and shows the new Member to a person who comes back.
		const row = personRow(page, joined.invitee.email);
		await expect(row).toHaveCount(0);
		await returnToTab(page);
		await expect(row).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		await expect(row).toContainText(joined.invitee.name);

		// A Member becomes an admin of the Team and a Member again.
		const card = await openPerson(page, joined.invitee.email);
		for (const role of ["team_role_admin", "team_role_member"] as const) {
			const choice = card.getByRole("radio", { name: uiText(role) });
			await choice.click();
			await expect(choice).toBeChecked({ timeout: VAULT_READY_TIMEOUT_MS });
		}

		await openVault(page, firstVaultId);
		await addVaultMember(page, joined.invitee.email);

		const vaultRow = memberRow(page, joined.invitee.email);
		const role = vaultRow.getByTestId("member-role");
		await expect(role).toContainText(uiText("vaults_common_role_member"));
		await role.click();
		await page
			.getByRole("menuitemradio", {
				name: uiText("vaults_common_role_read_only"),
			})
			.click();
		await expect(role).toContainText(uiText("vaults_common_role_read_only"), {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await closeVaultMembers(page);
		await openVault(page, secondVaultId);
		await addVaultMember(page, joined.invitee.email);
		await closeVaultMembers(page);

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
		// reached the member's Replica through Sync. An Item in the read-only Vault
		// cannot be edited; one in the Vault they still hold as a member can.
		await joined.memberPage
			.locator(`a[href="/vaults/${firstVaultId}"]`)
			.first()
			.click();
		await expect(
			joined.memberPage.getByTestId("vault-detail-list"),
		).toHaveAttribute("data-vault-id", firstVaultId, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		const editButton = joined.memberPage.getByTestId("item-edit-button");
		await openItem(joined.memberPage, firstItemTitle);
		await expect(editButton).toHaveCount(0, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await openVault(joined.memberPage, secondVaultId);
		await joined.memberPage.getByTestId("item-row").first().click();
		await expect(editButton).toBeVisible();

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
		await openPerson(page, joined.invitee.email);
		await page.getByTestId("remove-person").click();
		const confirm = page.getByTestId("remove-person-question");
		const [name = ""] = joined.invitee.name.split(" ");
		await expect(confirm).toContainText(
			uiText("person_remove_question", { name }),
		);
		await confirm
			.getByRole("button", { name: uiText("members_remove", { name }) })
			.click();

		await expect(
			toastWithText(page, uiText("person_removed", { name })),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		expect(finalized).toHaveLength(3);
		expect(new Set(finalized).size).toBe(2);

		await openVault(page, firstVaultId);
		await expectKeyDue(page, false);
		await expect(itemRow(page, firstItemTitle)).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});

		await openTeamPage(page);
		await expect(personRow(page, joined.invitee.email)).toHaveCount(0, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await expect(personRow(page, owner.email)).toBeVisible();

		// The rotation has to leave the owner's own copy of the vault key usable,
		// and the vault has to be theirs alone again.
		await openVault(page, firstVaultId);
		await openItem(page, firstItemTitle);
		await expectAttachmentDownload(
			page,
			attachmentName,
			firstAttachmentContents,
		);
		const remaining = await openVaultMembers(page);
		await expect(remaining.getByTestId("member-row")).toHaveCount(1, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await closeVaultMembers(page);
		await openVault(page, secondVaultId);
		await expectKeyDue(page, false);
		await expect(itemRow(page, secondItemTitle)).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});

		// The removal signs the member's browser out, so both Vaults leave the open page. The master
		// password alone does not open it any more, and a full sign-in shows neither Vault.
		const expectNeitherVault = async () => {
			for (const vaultId of [firstVaultId, secondVaultId])
				await expect(
					joined.memberPage.locator(`a[href="/vaults/${vaultId}"]`),
				).toHaveCount(0, { timeout: VAULT_READY_TIMEOUT_MS });
		};
		await expectNeitherVault();
		await expect(
			joined.memberPage.getByRole("heading", {
				name: uiText("left_team_title"),
			}),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		await signIn(joined.memberPage, joined.invitee);
		await expect(joined.memberPage.getByTestId("new-vault-button")).toBeVisible(
			{ timeout: VAULT_READY_TIMEOUT_MS },
		);
		await expectNeitherVault();
	} finally {
		await joined.close();
	}
});

test("leaving and deleting an account leave a Vault that asks its owner for a new key", async ({
	page,
	browser,
}) => {
	// Pays for two more signups: one member leaves, and one stays in the Vault.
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
		await closeVaultMembers(page);
		await addVaultMember(page, staying.invitee.email, 3);
		await closeVaultMembers(page);

		const member = leaving.memberPage;
		await openVault(member, vaultId);
		await openItem(member, itemTitle);
		await expect(member.getByRole("heading", { name: itemTitle })).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await leaveTeam(member, leaving.invitee.email, owner.organizationName);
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
		// The owner gave the access on their first device, so this one asks once who belongs in the Vault.
		await confirmVaultMembers(other, staying.invitee.email);
		await expectKeyDue(other, true);
		await replaceVaultKey(other);

		// One Item is too little to check the new key with, so the member is asked. Then the work is
		// sealed again under the new key before the owner can read it.
		await memberNetwork.setOffline(false);
		const question = staying.memberPage.getByTestId("unconfirmed-key-notice");
		await expect(question).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		await expect(itemRow(staying.memberPage, itemTitle)).toBeVisible();
		await expect(itemRow(other, writtenOffline)).toHaveCount(0);
		await question
			.getByRole("button", { name: uiText("key_notice_ask") })
			.click();
		await staying.memberPage
			.getByTestId("vault-key-talk")
			.getByRole("button", {
				name: uiText("key_talk_yes", {
					name: owner.name.split(" ")[0] ?? "",
				}),
			})
			.click();
		await expect(question).toHaveCount(0);
		await expect(itemRow(other, writtenOffline)).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await openItem(other, writtenOffline);
		await expect(itemCard(other).getByText("under-the-old-key")).toBeVisible();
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
		await deleteAccount(staying.memberPage, staying.invitee);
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
	// Pays for one second signup, into a team of its own: an account that exists *and*
	// still has an invitation outstanding.
	test.setTimeout(SECOND_ACCOUNT_BUDGET_MS);
	await signIn(page, owner);
	await openTeamPage(page);

	const invitee = { ...generateTestUser(), email: inviteeAddress() };
	await inviteMember(page, invitee.email);

	const context = await browser.newContext();
	try {
		const invitedPage = await context.newPage();
		await signUp(invitedPage, invitee);

		const pending = invitedPage.getByText(
			uiText("invitation_to", { team: owner.organizationName }),
		);
		await gotoRoute(invitedPage, "/vaults", pending);
		await expect(
			invitedPage.getByText(`From ${owner.name}.`, { exact: false }),
		).toBeVisible();

		// Accepting is refused: this account owns an organization, and nobody is in two teams.
		const accept = invitedPage.getByRole("button", {
			name: uiText("dashboard_pending_action_accept"),
		});
		await accept.click();
		await expect(
			invitedPage
				.locator("[data-sonner-toast]")
				.filter({ has: invitedPage.locator(".text-danger-ink") })
				.first(),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });

		await invitedPage.getByTestId("invitation-decline-button").click();
		await expect(
			toastWithText(invitedPage, uiText("dashboard_pending_toast_declined")),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });

		await reloadRoute(
			invitedPage,
			"/vaults",
			invitee.password,
			invitedPage.getByTestId("user-menu"),
		);
		await expect(pending).toHaveCount(0, { timeout: VAULT_READY_TIMEOUT_MS });
	} finally {
		await context.close();
	}

	// The owner's open Team page learns of it when the owner comes back to the tab.
	const row = invitationRow(page, invitee.email);
	await expect(row).not.toContainText(uiText("invitation_declined"));
	await returnToTab(page);
	await expect(row).toContainText(uiText("invitation_declined"), {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
});

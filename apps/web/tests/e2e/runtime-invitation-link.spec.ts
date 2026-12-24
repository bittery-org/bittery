import type { Page } from "@playwright/test";
import { nanoid } from "nanoid";
import {
	enterCredentials,
	expect,
	generateTestUser,
	signIn,
	signUp,
	signUpFromInvite,
	type TestUser,
	test,
} from "../fixtures/auth";
import { uiText } from "../fixtures/messages";
import {
	giveWaitingVaults,
	inviteMember,
	leaveTeam,
	newcomerCard,
	openTeamPage,
	personRow,
} from "../fixtures/team";
import {
	createItem,
	createVault,
	openItem,
	openSetting,
	openSettings,
	openVault,
	returnToTab,
	toastWithText,
	unlock,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

/**
 * Answering the link of an Invitation with an Account that exists already.
 *
 * Every link is opened as a new document, so each visit also starts locked.
 */

let owner: TestUser;

function invitee(): TestUser {
	return {
		...generateTestUser(),
		email: `invited-${nanoid(8).toLowerCase()}@test.bittery.com`,
	};
}

/** Adds a login to the Vault on the page and answers its title. */
async function createLogin(page: Page): Promise<string> {
	const title = `Login ${nanoid(6)}`;
	await createItem(page, "login", async (sheet) => {
		await sheet.locator("#title").fill(title);
		await sheet.locator("#username").fill("somebody");
	});
	return title;
}

test.beforeAll(async ({ browser }) => {
	test.setTimeout(300000);
	const context = await browser.newContext();
	try {
		owner = await signUp(await context.newPage(), generateTestUser());
	} finally {
		await context.close();
	}
});

test("somebody who left the Team comes back and keeps their own Vault", async ({
	page,
	browser,
}) => {
	test.setTimeout(480000);
	await signIn(page, owner);
	const sharedName = `Shared ${nanoid(6)}`;
	const sharedVault = await createVault(page, sharedName, { type: "team" });
	const sharedItem = await createLogin(page);
	await openTeamPage(page);
	const invited = invitee();
	const firstLink = await inviteMember(page, invited.email);

	const context = await browser.newContext();
	try {
		const member = await context.newPage();
		const returning = await signUpFromInvite(member, firstLink, invited);
		await member.locator('a[href="/vaults"]').first().click();
		// Signup creates this Vault and names it so.
		const personalId =
			(await member
				.getByTestId("vault-nav-link")
				.filter({ hasText: uiText("vault_first_name") })
				.getAttribute("data-vault-id")) ?? "";
		await openVault(member, personalId);
		const personalItem = await createLogin(member);
		await leaveTeam(member, returning.email, owner.organizationName);

		await returnToTab(page);
		await expect(personRow(page, returning.email)).toHaveCount(0, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		const link = await inviteMember(page, returning.email, "member", [
			sharedName,
		]);

		// The link opens a new document, so it starts locked, and leaving ended the Session.
		await member.goto(link);
		await unlock(member, returning.password);
		await expect(
			member.getByRole("heading", {
				name: uiText("invite_title", { name: owner.name }),
			}),
		).toBeFocused({ timeout: VAULT_READY_TIMEOUT_MS });
		await expect(
			member.getByText(uiText("invite_text", { team: owner.organizationName })),
		).toBeVisible();
		await member.getByRole("button", { name: uiText("invite_accept") }).click();
		await expect(
			toastWithText(
				member,
				uiText("dashboard_pending_toast_joined", {
					teamName: owner.organizationName,
				}),
			),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		await member.waitForURL("**/team");
		await expect(personRow(member, owner.email)).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await expect(personRow(member, returning.email)).toBeVisible();

		await giveWaitingVaults(page, returning.email, [sharedName]);
		await openVault(member, sharedVault);
		await openItem(member, sharedItem);
		await openVault(member, personalId);
		await openItem(member, personalItem);
	} finally {
		await context.close();
	}
});

test("an invited person gets two Vaults with one click", async ({
	page,
	browser,
}) => {
	test.setTimeout(480000);
	await signIn(page, owner);
	const vaults: { id: string; name: string; item: string }[] = [];
	for (const kind of ["Hosting", "Finance"]) {
		const name = `${kind} ${nanoid(6)}`;
		const id = await createVault(page, name, { type: "team" });
		vaults.push({ id, name, item: await createLogin(page) });
	}
	const names = vaults.map(({ name }) => name);
	await openTeamPage(page);
	const invited = invitee();
	const link = await inviteMember(page, invited.email, "member", names);

	const context = await browser.newContext();
	try {
		const member = await context.newPage();
		await signUpFromInvite(member, link, invited);
		await member.locator('a[href="/vaults"]').first().click();
		await expect(
			member
				.getByTestId("vault-nav-link")
				.filter({ hasText: uiText("vault_first_name") }),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		for (const { id } of vaults)
			await expect(member.locator(`a[href="/vaults/${id}"]`)).toHaveCount(0);
		await expect(
			member.getByText(
				uiText("own_wait", {
					name: owner.name.split(" ")[0] ?? "",
					count: vaults.length,
				}),
			),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });

		// Whoever gives access can look at the same eight words as the person in their settings.
		await returnToTab(page);
		const card = newcomerCard(page, invited.email);
		await card
			.getByRole("button", {
				name: uiText("key_words_of", {
					name: invited.name.split(" ")[0] ?? "",
				}),
			})
			.click({ timeout: VAULT_READY_TIMEOUT_MS });
		const shown = card.getByTestId("key-words");
		await expect(shown).toHaveAttribute("aria-busy", "false");
		await openSettings(member);
		const own = await openSetting(member, "words");
		await expect(own.getByTestId("key-words")).toHaveText(
			await shown.innerText(),
			{ useInnerText: true },
		);

		await giveWaitingVaults(page, invited.email, names);

		for (const { id, item } of vaults) {
			await openVault(member, id);
			await openItem(member, item);
		}
	} finally {
		await context.close();
	}
});

test("an Invitation for another address is not answered before the Account is switched", async ({
	page,
	browser,
}) => {
	test.setTimeout(300000);
	const signup = await browser.newContext();
	let invited: TestUser;
	try {
		invited = await signUp(await signup.newPage(), invitee());
	} finally {
		await signup.close();
	}

	await signIn(page, owner);
	await openTeamPage(page);
	const link = await inviteMember(page, invited.email);
	await page.goto(link);
	await expect(
		page.getByText(
			uiText("invite_other_text", {
				invited: invited.email,
				current: owner.email,
			}),
		),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	const accept = page.getByRole("button", {
		name: uiText("invite_accept"),
	});
	await expect(accept).toHaveCount(0);

	// The browser forgets the Secret Key of the other Account, so it asks first.
	const switchAccount = uiText("unlock_leave_action");
	await page.getByRole("button", { name: switchAccount }).click();
	await page
		.getByTestId("leave-account-question")
		.getByRole("button", { name: switchAccount })
		.click();
	await page
		.getByRole("button", { name: uiText("invite_have_account") })
		.click({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect(page.locator("#email")).toHaveValue(invited.email);
	await enterCredentials(page, invited);

	// This Account owns a Team, so the Server refuses, and the Invitation stays open.
	await accept.click({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect(
		toastWithText(page, uiText("team_invitation_error_refused")),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });

	await page.getByRole("button", { name: uiText("invite_decline") }).click();
	await expect(
		toastWithText(page, uiText("dashboard_pending_toast_declined")),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await page.waitForURL("**/vaults");

	await page.goto(link);
	await expect(
		page.getByRole("heading", { name: uiText("invite_declined_title") }),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
});

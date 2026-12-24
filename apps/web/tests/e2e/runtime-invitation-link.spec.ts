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
import { uiText } from "../fixtures/messages";
import {
	giveWaitingVaults,
	inviteMember,
	leaveTeam,
	memberRow,
	openTeamPage,
} from "../fixtures/team";
import {
	createItem,
	createVault,
	openItem,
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
				.filter({ hasText: "Personal" })
				.getAttribute("data-vault-id")) ?? "";
		await openVault(member, personalId);
		const personalItem = await createLogin(member);
		await leaveTeam(member, owner.organizationName);

		await returnToTab(page);
		await expect(memberRow(page, returning.email)).toHaveCount(0, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		const link = await inviteMember(page, returning.email, "member", [
			sharedName,
		]);

		// The link opens a new document, so it starts locked, and leaving ended the Session.
		await member.goto(link);
		await unlock(member, returning.password);
		await expect(
			member.getByRole("heading", { name: uiText("auth_invite_header_title") }),
		).toBeFocused({ timeout: VAULT_READY_TIMEOUT_MS });
		await expect(member.getByText(owner.organizationName)).toBeVisible();
		await member
			.getByRole("button", { name: uiText("auth_invite_action_accept") })
			.click();
		await expect(
			toastWithText(
				member,
				uiText("dashboard_pending_toast_joined", {
					teamName: owner.organizationName,
				}),
			),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		await member.waitForURL("**/team");
		await expect(memberRow(member, owner.email)).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await expect(memberRow(member, returning.email)).toBeVisible();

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
			member.getByTestId("vault-nav-link").filter({ hasText: "Personal" }),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		for (const { id } of vaults)
			await expect(member.locator(`a[href="/vaults/${id}"]`)).toHaveCount(0);

		// Whoever gives access sees the same eight words as the person in their settings.
		await returnToTab(page);
		const shown = memberRow(page, invited.email).getByTestId("key-words");
		await expect(shown).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		await member.locator('a[href="/settings"]').first().click();
		await member
			.getByRole("tab", { name: uiText("settings_tab_security"), exact: true })
			.click();
		await expect(member.getByTestId("key-words")).toHaveText(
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
			uiText("auth_invite_other_account", {
				invitedEmail: invited.email,
				currentEmail: owner.email,
			}),
		),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	const accept = page.getByRole("button", {
		name: uiText("auth_invite_action_accept"),
	});
	await expect(accept).toHaveCount(0);

	// Without an Account for that address the signup comes first; this person has one.
	await page
		.getByRole("button", { name: uiText("auth_invite_action_switch_account") })
		.click();
	const signupForm = page.getByTestId("signup-form");
	await expect(signupForm.locator("#email")).toHaveValue(invited.email, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await page
		.getByRole("button", { name: uiText("auth_signup_button_have_account") })
		.click();
	await page.locator("#email").fill(invited.email);
	await page.locator("#secretKey").fill(invited.secretKey);
	await unlock(page, invited.password);

	// This Account owns a Team, so the Server refuses, and the Invitation stays open.
	await accept.click({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect(
		toastWithText(page, uiText("team_invitation_error_refused")),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });

	await page
		.getByRole("button", { name: uiText("auth_invite_action_decline") })
		.click();
	await expect(
		toastWithText(page, uiText("dashboard_pending_toast_declined")),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await page.waitForURL("**/home");

	await page.goto(link);
	await expect(
		page.getByRole("heading", { name: uiText("auth_invite_used_title") }),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
});

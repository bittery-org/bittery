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
import { runE2eSql, sqlString } from "../fixtures/e2e-database";
import { uiText } from "../fixtures/messages";
import { inviteMember, memberRow, openTeamPage } from "../fixtures/team";
import {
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
const accepting = invitee();
const declining = invitee();
const links = new Map<string, string>();

function invitee(): TestUser {
	return {
		...generateTestUser(),
		email: `invited-${nanoid(8).toLowerCase()}@test.bittery.com`,
	};
}

test.beforeAll(async ({ browser }) => {
	test.setTimeout(480000);
	const context = await browser.newContext();
	try {
		const page = await context.newPage();
		owner = await signUp(page, generateTestUser(), { plan: "team" });
		activateTeamPlan(owner.email);
		await openTeamPage(page);
		// Before their signup: the Server invites nobody who has an Account.
		for (const { email } of [accepting, declining])
			links.set(email, await inviteMember(page, email));
	} finally {
		await context.close();
	}
});

test("somebody who is locked comes back to the Invitation and joins the Team", async ({
	page,
}) => {
	test.setTimeout(300000);
	await signUp(page, accepting);
	// Every signup creates a Team, and nobody can be in two. Until ticket 132 only the database
	// can make an Account that may still join one.
	const left = runE2eSql(
		`UPDATE "user" SET team_id = NULL WHERE email = '${sqlString(accepting.email)}'`,
	);
	expect(left).toBe("UPDATE 1");

	await page.goto(links.get(accepting.email) ?? "");
	await unlock(page, accepting.password);
	const heading = page.getByRole("heading", {
		name: uiText("auth_invite_header_title"),
	});
	await expect(heading).toBeFocused({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect(page.getByText(owner.organizationName)).toBeVisible();

	await page
		.getByRole("button", { name: uiText("auth_invite_action_accept") })
		.click();
	await expect(
		toastWithText(
			page,
			uiText("dashboard_pending_toast_joined", {
				teamName: owner.organizationName,
			}),
		),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await page.waitForURL("**/team");
	await expect(memberRow(page, owner.email)).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(memberRow(page, accepting.email)).toBeVisible();
});

test("an Invitation for another address is not answered before the Account is switched", async ({
	page,
	browser,
}) => {
	test.setTimeout(300000);
	const link = links.get(declining.email) ?? "";
	const signup = await browser.newContext();
	let invited: TestUser;
	try {
		invited = await signUp(await signup.newPage(), declining);
	} finally {
		await signup.close();
	}

	await signIn(page, owner);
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

	// This Account has a Team, so the Server refuses, and the Invitation stays open.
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

import { nanoid } from "nanoid";
import { expect, generateTestUser, signUp, test } from "../fixtures/auth";
import { uiText } from "../fixtures/messages";
import { inviteMember, openTeamPage } from "../fixtures/team";
import { toastWithText, VAULT_READY_TIMEOUT_MS } from "../fixtures/vault";

test("current User sees and declines a pending Team invitation through Runtime", async ({
	page,
	browser,
}) => {
	test.setTimeout(480000);
	const owner = await signUp(page, generateTestUser());
	await openTeamPage(page);

	// This Account owns an organization, so the Server refuses to let it join another one.
	const invitee = {
		...generateTestUser(),
		email: `runtime-invitee-${nanoid(8).toLowerCase()}@test.bittery.com`,
	};
	await inviteMember(page, invitee.email);
	const context = await browser.newContext();
	try {
		const invitedPage = await context.newPage();
		await signUp(invitedPage, invitee);
		const pendingTitle = invitedPage.getByText(
			uiText("invitation_to", { team: owner.organizationName }),
		);
		// signUp already landed on the live, unlocked first page. Reloading it
		// would retire that Runtime before it can publish the pending invitation.
		await expect(invitedPage).toHaveURL(/\/vaults(?:[?#]|$)/);
		await expect(pendingTitle).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		await expect(
			invitedPage.getByText(`From ${owner.name}.`, { exact: false }),
		).toBeVisible();

		await invitedPage
			.getByRole("button", { name: uiText("dashboard_pending_action_accept") })
			.click();
		await expect(
			invitedPage
				.locator("[data-sonner-toast]")
				.filter({ has: invitedPage.locator(".text-danger-ink") })
				.first(),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		await expect(pendingTitle).toBeVisible();

		await invitedPage.getByTestId("invitation-decline-button").click();
		await expect(
			toastWithText(invitedPage, uiText("dashboard_pending_toast_declined")),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		await expect(pendingTitle).toHaveCount(0, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
	} finally {
		await context.close();
	}
});

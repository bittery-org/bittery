/** Team helpers: the `/team` page and the invite dialog. */
import { expect, type Locator, type Page } from "@playwright/test";
import { uiText } from "./messages";
import {
	cssAttributeValue,
	gotoRoute,
	returnToTab,
	toastWithText,
	VAULT_READY_TIMEOUT_MS,
} from "./vault";

export type TeamRole = "member" | "admin";

/** Open `/team` and wait for the people, who only render once the Team loads. */
export async function openTeamPage(page: Page): Promise<void> {
	const ready = page.getByTestId("person-row").first();
	const link = page.locator('a[href="/team"]').first();
	if (await link.isVisible()) {
		// Keep the process-owned Runtime unlocked during ordinary in-app navigation.
		await link.click();
		await expect(ready).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		return;
	}
	await gotoRoute(page, "/team", ready);
}

/** Somebody in the Team, addressed by the email that the row shows. */
export function personRow(page: Page, email: string): Locator {
	return page.getByTestId("person-row").filter({ hasText: email });
}

/** Open what the Team page knows about one person. */
export async function openPerson(page: Page, email: string): Promise<Locator> {
	await personRow(page, email).getByRole("button").first().click();
	const card = page.getByTestId("person-card");
	await expect(card).toBeVisible();
	return card;
}

/** Somebody who was invited and has not answered yet. */
export function invitationRow(page: Page, email: string): Locator {
	return page.getByTestId("invitation-row").filter({ hasText: email });
}

/** Withdraw an Invitation, with the question that comes before it. */
export async function withdrawInvitation(
	page: Page,
	email: string,
): Promise<void> {
	await invitationRow(page, email).getByTestId("invitation-withdraw").click();
	await page
		.getByTestId("withdraw-invitation-question")
		.getByRole("button", { name: uiText("invitation_withdraw") })
		.click();
	await expect(toastWithText(page, uiText("invitation_withdrawn"))).toBeVisible(
		{ timeout: VAULT_READY_TIMEOUT_MS },
	);
	await expect(invitationRow(page, email)).toHaveCount(0, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
}

/**
 * Open an invite link, in a fresh context or a signed-in one.
 *
 * `ready` is what that visitor is expected to get - a signup form, an
 * accept/decline prompt, or a dead-link notice - because `/invite/$token`
 * renders a different screen for each and shares no wrapper between them.
 */
export async function openInviteLink(
	page: Page,
	inviteUrl: string,
	ready: Locator,
): Promise<void> {
	await gotoRoute(page, inviteUrl, ready);
}

/** Somebody who sees a Vault, in its dialog, addressed by the email it renders. */
export function memberRow(page: Page, email: string): Locator {
	return page.locator(
		`[data-testid="member-row"][data-member-email="${cssAttributeValue(email)}"]`,
	);
}

/**
 * Send an invitation from `/team` and return the invite URL.
 *
 * The link is shown once, inside the dialog: only the token's SHA-256 digest is
 * stored, so nothing can hand it back afterwards.
 */
export async function inviteMember(
	page: Page,
	email: string,
	role: TeamRole = "member",
	/** The names of the Vaults that wait for the person after joining. */
	vaults: readonly string[] = [],
): Promise<string> {
	await page.getByTestId("invite-button").click();
	const dialog = page.getByTestId("invite-dialog");
	await expect(dialog).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await dialog.locator("#invite-email").fill(email);
	if (role !== "member")
		await dialog
			.getByRole("radio", { name: uiText("team_role_admin") })
			.click();
	if (vaults.length > 0) {
		await dialog.getByTestId("choose-vaults-button").click();
		for (const vault of vaults)
			await page.getByRole("option", { name: vault, exact: true }).click();
		await page
			.getByRole("button", { name: uiText("apply"), exact: true })
			.click();
		await expect(dialog.getByTestId("wished-vault")).toHaveCount(vaults.length);
	}
	await page.getByTestId("invite-submit-button").click();

	const inviteLink = page.getByTestId("invite-link-value");
	await expect(inviteLink).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	const inviteUrl = (await inviteLink.innerText()).trim();

	await dialog.getByRole("button", { name: uiText("done") }).click();
	await expect(dialog).toBeHidden();
	return inviteUrl;
}

/** Gives somebody who joined the Vaults of their Invitation, on the open Team page. */
export async function giveWaitingVaults(
	page: Page,
	email: string,
	vaults: readonly string[],
): Promise<void> {
	await returnToTab(page);
	const card = newcomerCard(page, email);
	for (const vault of vaults)
		await expect(card).toContainText(vault, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
	await card
		.getByRole("button", { name: uiText("access_give"), exact: true })
		.click();
	await expect(card).toHaveCount(0, { timeout: VAULT_READY_TIMEOUT_MS });
}

/** Somebody who has joined and waits for Vaults. */
export function newcomerCard(page: Page, email: string): Locator {
	return page.locator(
		`[data-testid="newcomer"][data-member-email="${cssAttributeValue(email)}"]`,
	);
}

/** Leaves the Team for a personal one. That ends every Session, so the next page asks to unlock. */
export async function leaveTeam(
	page: Page,
	email: string,
	teamName: string,
): Promise<void> {
	await openTeamPage(page);
	await openPerson(page, email);
	await page.getByTestId("leave-team").click();
	const confirm = page.getByTestId("leave-team-question");
	await expect(confirm).toContainText(
		uiText("team_leave_question", { team: teamName }),
	);
	await confirm.getByRole("button", { name: uiText("team_leave") }).click();
	await expect(toastWithText(page, uiText("team_left"))).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
}

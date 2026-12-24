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

/** Open `/team` and wait for the tabs, which only render once the team loads. */
export async function openTeamPage(page: Page): Promise<void> {
	const ready = page.getByRole("tab", {
		name: uiText("team_page_tab_members"),
	});
	const link = page.locator('a[href="/team"]').first();
	if (await link.isVisible()) {
		// Keep the process-owned Runtime unlocked during ordinary in-app navigation.
		await link.click();
		await expect(ready).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		return;
	}
	await gotoRoute(page, "/team", ready);
}

/** Switch to one of the `/team` tabs and wait for it to become the active one. */
export async function openTeamTab(
	page: Page,
	messageKey:
		| "team_page_tab_members"
		| "team_page_tab_invitations"
		| "team_page_tab_settings",
): Promise<void> {
	const tab = page.getByRole("tab", { name: uiText(messageKey) });
	await tab.click();
	await expect(tab).toHaveAttribute("data-state", "active");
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

/** One team- or vault-member card, addressed by the email it renders. */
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
	await page
		.getByRole("button", { name: uiText("team_invite_dialog_trigger") })
		.click();
	const dialog = page.getByTestId("invite-dialog");
	await expect(dialog).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await dialog.locator("#email").fill(email);
	if (role !== "member") {
		await dialog.getByRole("combobox").click();
		await page.getByRole("option", { name: uiText("team_role_admin") }).click();
	}
	for (const vault of vaults)
		await dialog.getByRole("checkbox", { name: vault, exact: true }).check();
	await page.getByTestId("invite-submit-button").click();

	const inviteLink = page.getByTestId("invite-link-value");
	await expect(inviteLink).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	const inviteUrl = (await inviteLink.innerText()).trim();

	await dialog
		.getByRole("button", { name: uiText("team_common_action_cancel") })
		.click();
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
	const row = memberRow(page, email);
	for (const vault of vaults)
		await expect(row.getByRole("status")).toContainText(vault, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
	await row
		.getByRole("button", { name: uiText("team_members_action_give_access") })
		.click();
	await expect(
		toastWithText(page, uiText("team_members_toast_access_given")),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect(row.getByRole("status")).toHaveCount(0);
}

/** Leaves the Team for a personal one. That ends every Session, so the next page asks to unlock. */
export async function leaveTeam(page: Page, teamName: string): Promise<void> {
	await openTeamPage(page);
	await openTeamTab(page, "team_page_tab_settings");
	await page
		.getByRole("button", { name: uiText("team_leave_dialog_trigger") })
		.click();
	const confirm = page.getByRole("alertdialog");
	await expect(confirm).toContainText(
		uiText("team_leave_dialog_description", { teamName }),
	);
	await confirm
		.getByRole("button", { name: uiText("team_leave_dialog_action_confirm") })
		.click();
	await expect(
		toastWithText(page, uiText("team_leave_dialog_toast_left")),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
}

/**
 * Share-link helpers: the form and the new link in the open card
 * (`packages/app/src/sharing`) and the recipient-side page
 * `apps/web/src/routes/share.$token.tsx`.
 *
 * The share key rides in the URL fragment and exists only in the card that made
 * the link, so every helper here hands the *whole* URL around - a link
 * split into parts and reassembled without its `#` fragment is permanently
 * undecryptable.
 */
import { expect, type Locator, type Page } from "@playwright/test";
import { DEFAULT_E2E_DATABASE, runE2eSql, sqlString } from "./e2e-database";
import { uiText } from "./messages";
import { openItemMenu, VAULT_READY_TIMEOUT_MS } from "./vault";

export type ShareAccessMode = "anyone" | "email-restricted";
export type ShareExpiration = "1hour" | "1day" | "7days" | "30days";

export interface CreateShareLinkOptions {
	accessMode?: ShareAccessMode;
	expiresIn?: ShareExpiration;
	oneTimeUse?: boolean;
	/** Required by the form when `accessMode` is `email-restricted`. */
	allowedEmail?: string;
	/** Off without a choice here. The form itself has it on. */
	showSenderName?: boolean;
	/**
	 * Press the copy button before closing. Without it the card asks before it
	 * closes, and the caller has to answer.
	 */
	copyBeforeClose?: boolean;
}

const EXPIRATION_LABELS: Record<ShareExpiration, string> = {
	"1hour": uiText("share_for_hour"),
	"1day": uiText("share_for_day"),
	"7days": uiText("share_for_week"),
	"30days": uiText("share_for_month"),
};

/** Turn the open card into the form for a link. */
export async function openShareForm(page: Page): Promise<Locator> {
	await page.getByTestId("item-share-button").click();
	const form = page.getByTestId("share-form");
	await expect(form).toBeVisible();
	return form;
}

/** Create one share link for the open item and return the complete URL, fragment included. */
export async function createShareLink(
	page: Page,
	options: CreateShareLinkOptions = {},
): Promise<string> {
	const form = await openShareForm(page);
	if (options.accessMode === "email-restricted") {
		await form
			.getByRole("radio", { name: uiText("share_certain_people") })
			.click();
		await form.getByTestId("share-email").fill(options.allowedEmail ?? "");
	}
	if (options.expiresIn)
		await form
			.getByRole("radio", { name: EXPIRATION_LABELS[options.expiresIn] })
			.click();
	if (options.oneTimeUse) await form.getByTestId("share-once").click();
	if (!options.showSenderName) await form.getByTestId("share-name").click();
	await form.getByTestId("share-create-button").click();

	const linkValue = page.getByTestId("share-link-value");
	await expect(linkValue).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	const shareUrl = (await linkValue.innerText()).trim();
	if (!shareUrl.includes("#")) {
		throw new Error(`Share link has no fragment key: ${shareUrl}`);
	}

	if (options.copyBeforeClose !== false) {
		await copyShareLink(page);
		await page.getByTestId("share-done-button").click();
		await expect(linkValue).toHaveCount(0);
	}

	return shareUrl;
}

/** Press the copy button, after which the link can be left. */
export async function copyShareLink(page: Page): Promise<void> {
	await page.getByTestId("share-copy-button").click();
}

/** Answer an AlertDialog by the label of its action button. */
export async function confirmAlertDialog(
	page: Page,
	actionLabel: string,
): Promise<void> {
	const alert = page.getByRole("alertdialog");
	await expect(alert).toBeVisible();
	await alert.getByRole("button", { name: actionLabel }).click();
	await expect(alert).toBeHidden();
}

/** Turn the open card to all links of its Item. */
export async function openShareHistory(page: Page): Promise<Locator> {
	await openItemMenu(page);
	await page
		.getByRole("menuitem", { name: uiText("item_share_history") })
		.click();
	const links = page.getByTestId("links-view");
	await expect(links).toBeVisible();
	return links;
}

/** The one row of the history list that is still revocable, i.e. still active. */
export function revokeButton(page: Page): Locator {
	return page.getByTestId("share-revoke-button");
}

/**
 * Backdate every share link on one item so the recipient page has to show its
 * expired state.
 *
 * The form's shortest expiry is one hour and the server derives `expires_at`
 * from its own clock, so there is nothing to fast-forward from the client -
 * waiting it out, or faking the browser's clock, would prove nothing about the
 * server's own check.
 */
export function expireShareLinksForItem(
	itemId: string,
	database = DEFAULT_E2E_DATABASE,
): void {
	const result = runE2eSql(
		`UPDATE share_link SET expires_at = now() - interval '1 hour' WHERE item_id = '${sqlString(itemId)}' AND status = 'active'`,
		database,
	);
	if (result !== "UPDATE 1") {
		throw new Error(
			`Expected exactly one active share link on ${itemId}, psql said: ${result}`,
		);
	}
}

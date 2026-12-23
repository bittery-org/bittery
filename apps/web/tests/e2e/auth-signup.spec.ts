import type { Page } from "@playwright/test";
import {
	createInvitation,
	expect,
	saveEmergencyKit,
	signUp,
	type TestUser,
	test,
	vaultsOpenedByTypeScript,
} from "../fixtures/auth";
import { uiText } from "../fixtures/messages";
import { appShell, gotoRoute, VAULT_READY_TIMEOUT_MS } from "../fixtures/vault";

/** Signup through an Invitation. `first-signup.spec.ts` has the one without. */

/** PBKDF2 at 600k iterations, SRP registration and RSA key generation. */
const SIGNUP_BUDGET_MS = 240000;

/**
 * Any `toast.error`, whatever its wording.
 *
 * `@bittery/ui` renders every toast through `toast.custom`, so Sonner stamps
 * `data-type="default"` on all of them and the destructive icon tint is the
 * only thing in the DOM that distinguishes an error from a success. `.first()`
 * because an earlier one may still be on screen.
 */
function errorToast(page: Page) {
	return page
		.locator("[data-sonner-toast]")
		.filter({ has: page.locator(".text-destructive") })
		.first();
}

/** The address bar and everything that this origin stores as text. */
function visibleToScripts(page: Page): Promise<string> {
	return page.evaluate(() =>
		JSON.stringify([location.href, { ...localStorage }, { ...sessionStorage }]),
	);
}

/** Opens the signup form of an Invitation for this address. */
async function openSignup(page: Page, user: TestUser) {
	const form = page.getByTestId("signup-form");
	await gotoRoute(
		page,
		createInvitation(user.email, user.organizationName),
		form,
	);
	return form;
}

function saveKit(page: Page) {
	return saveEmergencyKit(
		page,
		page.getByTestId("emergency-kit-download-button"),
	);
}

test("the Emergency Kit comes first and its keys stay off the page", async ({
	page,
	testUser,
}) => {
	test.setTimeout(SIGNUP_BUDGET_MS);
	const form = await openSignup(page, testUser);
	// The Invitation is for this address and no other.
	await expect(form.locator("#email")).toHaveValue(testUser.email);
	await expect(form.locator("#email")).not.toBeEditable();
	await expect(form).toContainText(
		uiText("auth_signup_invited_to_join", {
			teamName: testUser.organizationName,
		}),
	);

	const submit = page.getByTestId("signup-submit-button");
	await expect(submit).toBeDisabled();
	await expect(submit).toContainText(
		uiText("auth_signup_button_download_kit_to_continue"),
	);
	const kit = await saveKit(page);
	const visible = await visibleToScripts(page);
	expect(visible).not.toContain(kit.secretKey);
	expect(visible).not.toContain(kit.recoveryKey);
	await expect(submit).toBeEnabled();

	// The kit no longer blocks the button, so the missing name does.
	await submit.click();
	expect(
		await form
			.locator("#name")
			.evaluate((input: HTMLInputElement) => input.validity.valueMissing),
	).toBe(true);
	await expect(page).toHaveURL(/\/invite\//);
});

test("a second Account for the same address is refused", async ({
	page,
	browser,
	testUser,
}) => {
	test.setTimeout(SIGNUP_BUDGET_MS);
	const first = await browser.newContext();
	try {
		await signUp(await first.newPage(), testUser);
	} finally {
		await first.close();
	}

	const form = await openSignup(page, testUser);
	await form.locator("#name").fill("Duplicate Signup");
	await form.locator("#password").fill(testUser.password);
	await saveKit(page);
	await page.getByTestId("signup-submit-button").click();

	await expect(errorToast(page)).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(page).toHaveURL(/\/invite\//);
	// The saved kit belongs to an Account that does not exist, so the page asks for the new one.
	await expect(page.getByTestId("auth-notice")).toHaveText(
		uiText("auth_signup_notice_not_created"),
	);
	await expect(page.getByTestId("signup-submit-button")).toBeDisabled();
	await saveKit(page);
	await expect(page.getByTestId("signup-submit-button")).toBeEnabled();
});

test("signing up ends in an unlocked Account", async ({ page, testUser }) => {
	test.setTimeout(SIGNUP_BUDGET_MS);
	const registeredUser = await signUp(page, testUser);
	await expect(appShell(page)).toBeVisible();

	// The account the server created is the one the browser holds keys for: its
	// Secret Key hint is the first two segments of the key that never left here.
	const accountTab = page.getByTestId("settings-tab-account");
	await gotoRoute(page, "/settings", accountTab);
	await accountTab.click();
	await expect(page.getByText(registeredUser.email).first()).toBeVisible();
	await expect(
		page.getByText(registeredUser.secretKey.split("-").slice(0, 2).join("-")),
	).toBeVisible();
	// Quick Unlock keeps the Secret Key on the Device. Nothing keeps the other two.
	const visible = await visibleToScripts(page);
	expect(visible).not.toContain(registeredUser.recoveryKey);
	expect(visible).not.toContain(registeredUser.password);
	// Desktop and the Extension open what Core sealed.
	expect(await vaultsOpenedByTypeScript(page, registeredUser)).toBe(1);
});

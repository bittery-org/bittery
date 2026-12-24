import { readFile } from "node:fs/promises";
import type { Page } from "@playwright/test";
import {
	createInvitation,
	expect,
	openInvitedSignup,
	saveEmergencyKit,
	signUp,
	submitSignupForm,
	type TestUser,
	test,
	vaultsOpenedByTypeScript,
} from "../fixtures/auth";
import { uiText } from "../fixtures/messages";
import { appShell, gotoRoute, VAULT_READY_TIMEOUT_MS } from "../fixtures/vault";

/** Signup through an Invitation. `first-signup.spec.ts` has the one without. */

/** PBKDF2 at 600k iterations, SRP registration and RSA key generation. */
const SIGNUP_BUDGET_MS = 240000;

/** The address bar and everything that this origin stores as text. */
function visibleToScripts(page: Page): Promise<string> {
	return page.evaluate(() =>
		JSON.stringify([
			location.href,
			history.state,
			{ ...localStorage },
			{ ...sessionStorage },
		]),
	);
}

/** Accepts an Invitation for this address, up to the first questions. */
function openSignup(page: Page, user: TestUser) {
	return openInvitedSignup(
		page,
		createInvitation(user.email, user.organizationName),
	);
}

test("the Invitation names the Team, and the Emergency Kit comes before the Account", async ({
	page,
	testUser,
}) => {
	test.setTimeout(SIGNUP_BUDGET_MS);
	const invitation = createInvitation(
		testUser.email,
		testUser.organizationName,
	);
	const accept = page.getByRole("button", { name: uiText("invite_accept") });
	await gotoRoute(page, invitation, accept);
	await expect(
		page.getByText(uiText("invite_text", { team: testUser.organizationName })),
	).toBeVisible();
	await accept.click();

	// The Invitation is for this address and no other, so nobody is asked for one.
	await expect(
		page.getByText(uiText("sign_up_invited_email", { email: testUser.email })),
	).toBeVisible();
	await expect(page.locator("#email")).toHaveCount(0);

	const next = page.getByRole("button", { name: uiText("outside_continue") });
	await next.click();
	await expect(page.locator("#name")).toBeFocused();
	await page.locator("#name").fill(testUser.name);
	await page.locator("#password").fill("short");
	await next.click();
	await expect(page.getByRole("alert")).toHaveText(
		uiText("master_password_too_short"),
	);
	await page.locator("#password").fill(testUser.password);
	await next.click();

	// Nobody gets on without the kit.
	await expect(page.getByTestId("kit-download")).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(page.getByTestId("kit-done")).toHaveCount(0);
	const kit = await saveEmergencyKit(page);
	await expect(page.getByTestId("kit-done")).toBeVisible();
	const visible = await visibleToScripts(page);
	expect(visible).not.toContain(kit.secretKey);
	expect(visible).not.toContain(kit.recoveryKey);
	expect(visible).not.toContain(testUser.password);
	// Saved, the keys are gone from the page.
	expect(await page.locator("main").innerText()).not.toContain(
		kit.secretKey.slice(-5),
	);
	await expect(page).toHaveURL(/\/invite\//);
});

test("the kit comes as text when nothing can make the PDF", async ({
	page,
	testUser,
}) => {
	test.setTimeout(SIGNUP_BUDGET_MS);
	await page.route(/pdf-lib/, (route) => route.abort());
	await openSignup(page, testUser);
	await page.locator("#name").fill(testUser.name);
	await page.locator("#password").fill(testUser.password);
	await page.keyboard.press("Enter");
	const [download] = await Promise.all([
		page.waitForEvent("download", { timeout: VAULT_READY_TIMEOUT_MS }),
		page.getByTestId("kit-download").click(),
	]);
	expect(download.suggestedFilename()).toBe("bittery-emergency-kit.txt");
	const kit = await readFile(await download.path(), "utf8");
	expect(kit).toMatch(/^Secret Key: A3-[A-Z2-7-]{31}$/m);
	expect(kit).toMatch(/^Recovery Key: R1-[A-Z2-7-]{43}$/m);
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

	await openSignup(page, testUser);
	const refused = await submitSignupForm(page, {
		...testUser,
		name: "Duplicate Signup",
	});

	// The saved kit belongs to an Account that does not exist, so the page asks for the new one.
	await expect(page.getByTestId("signup-ended")).toContainText(
		uiText("sign_up_not_created_title"),
		{ timeout: VAULT_READY_TIMEOUT_MS },
	);
	await expect(page).toHaveURL(/\/invite\//);
	await expect(page.getByTestId("kit-done")).toHaveCount(0);
	expect((await saveEmergencyKit(page)).secretKey).not.toBe(refused.secretKey);
	await expect(page.getByTestId("kit-done")).toBeEnabled();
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

import { nanoid } from "nanoid";
import {
	expect,
	generateTestUser,
	signIn,
	signUp,
	type TestUser,
	test,
} from "../fixtures/auth";
import { activateCloudPlan } from "../fixtures/billing";
import { runE2eSql, sqlString } from "../fixtures/e2e-database";
import { uiText } from "../fixtures/messages";
import { gotoRoute, reloadRoute } from "../fixtures/vault";

/**
 * Ticket 112: `/billing` after Runtime Sign-in. Plan, status and Attachment usage come
 * from the real Server through closed Runtime reads; the Session never leaves the Runtime,
 * so a legacy caller would answer 401 here.
 *
 * The E2E stack runs without Stripe, so only the Server's two provider-session answers are
 * stubbed, with a URL on a stub provider origin. Everything the page reads is real.
 */

const TEST_BUDGET_MS = 300_000;
const PROVIDER_ORIGIN = "https://provider.bittery-e2e.test";
const CHECKOUT_URL = `${PROVIDER_ORIGIN}/checkout/cs_e2e`;
const PORTAL_URL = `${PROVIDER_ORIGIN}/portal/bps_e2e`;

let owner: TestUser;

test.beforeAll(async ({ browser }) => {
	test.setTimeout(300_000);
	const context = await browser.newContext();
	try {
		owner = await signUp(await context.newPage(), generateTestUser());
	} finally {
		await context.close();
	}
	// The same columns a Stripe webhook writes: an active Personal plan with a provider
	// customer, so the page offers both an upgrade checkout and the billing portal.
	activateCloudPlan(owner.email, "personal");
	const result = runE2eSql(
		`UPDATE team SET stripe_customer_id = 'cus_e2e_${nanoid(12)}' WHERE id = (SELECT team_id FROM "user" WHERE lower(email) = lower('${sqlString(owner.email)}'))`,
	);
	if (result !== "UPDATE 1") {
		throw new Error(`Expected one team row for ${owner.email}: ${result}`);
	}
});

test("after Runtime Sign-in /billing reads through the Runtime and navigates to the provider", async ({
	page,
	context,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const checkoutBodies: unknown[] = [];
	await context.route("**/api/v1/billing/checkout-sessions", async (route) => {
		checkoutBodies.push(route.request().postDataJSON());
		await route.fulfill({
			status: 200,
			contentType: "application/json",
			body: JSON.stringify({ url: CHECKOUT_URL, sessionId: "cs_e2e" }),
		});
	});
	await context.route("**/api/v1/billing/portal-sessions", (route) =>
		route.fulfill({
			status: 200,
			contentType: "application/json",
			body: JSON.stringify({ url: PORTAL_URL }),
		}),
	);
	await context.route(`${PROVIDER_ORIGIN}/**`, (route) =>
		route.fulfill({
			status: 200,
			contentType: "text/html",
			body: "<!doctype html><title>Stub provider</title><h1>Stub provider</h1>",
		}),
	);

	await signIn(page, owner);

	const unauthorized: string[] = [];
	context.on("response", (response) => {
		if (response.status() === 401 && response.url().includes("/api/")) {
			unauthorized.push(
				`${response.request().method()} ${new URL(response.url()).pathname}`,
			);
		}
	});
	const heading = page.getByRole("heading", {
		name: uiText("billing_page_heading"),
	});
	await gotoRoute(page, "/billing", heading);

	// Plan and status from the Billing status read, usage from the Attachment usage read.
	await expect(
		page.getByText(uiText("billing_status_active")).first(),
	).toBeVisible();
	await expect(
		page.getByText(uiText("billing_plan_personal_name")).first(),
	).toBeVisible();
	await expect(
		page.getByText(uiText("billing_attachments_title")),
	).toBeVisible();
	await expect(
		page.getByText(uiText("billing_attachments_state_available")),
	).toBeVisible();
	await expect(
		page.getByText(uiText("billing_attachments_current_used")),
	).toBeVisible();

	// Checkout: Core accepted the provider's https URL and the page navigated to it.
	await page
		.getByRole("button", { name: uiText("billing_plan_upgrade") })
		.first()
		.click();
	await page.waitForURL(CHECKOUT_URL);
	expect(checkoutBodies).toEqual([{ plan: "family" }]);

	// Portal: the same, from a fresh document on the signed-in Device.
	await reloadRoute(page, "/billing", owner.password, heading);
	await page
		.getByRole("button", { name: uiText("billing_page_manage_stripe") })
		.click();
	await page.waitForURL(PORTAL_URL);

	expect(unauthorized).toEqual([]);
});

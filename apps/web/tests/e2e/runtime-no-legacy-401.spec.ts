import type { BrowserContext, Locator, Page } from "@playwright/test";
import {
	expect,
	generateTestUser,
	signIn,
	signUp,
	type TestUser,
	test,
} from "../fixtures/auth";
import { activateTeamPlan } from "../fixtures/billing";
import { uiText } from "../fixtures/messages";
import { openTeamTab } from "../fixtures/team";
import { gotoRoute, VAULT_READY_TIMEOUT_MS } from "../fixtures/vault";

/**
 * Ticket 114: after Runtime Sign-in, a signed-in session across Dashboard, Settings (Account,
 * Security, Devices), Billing, Admin and Team answers no request with 401. Runtime Sign-in
 * never fills the legacy token store, so any screen still on the legacy authenticated client
 * would show up here.
 *
 * Only rendering is exercised. The key-material ceremony dialogs on the Security tab read
 * only while open (ticket 110) and stay with 115; the Team avatar controls stay with 117.
 * Neither is opened or clicked here.
 *
 * One Team-plan owner: `/admin` needs the `teamManagement` entitlement, the Team plan and a
 * manager role, and `/billing` needs a manager role on a cloud plan.
 */

const TEST_BUDGET_MS = 300_000;

let owner: TestUser;

test.beforeAll(async ({ browser }) => {
	test.setTimeout(300_000);
	const context = await browser.newContext();
	try {
		owner = await signUp(await context.newPage(), generateTestUser(), {
			plan: "team",
		});
	} finally {
		await context.close();
	}
	activateTeamPlan(owner.email);
});

/** Every 401 from any page or Worker in the context, as `METHOD /path`. */
function recordUnauthorized(context: BrowserContext): string[] {
	const unauthorized: string[] = [];
	context.on("response", (response) => {
		if (response.status() !== 401) return;
		const { pathname } = new URL(response.url());
		unauthorized.push(`${response.request().method()} ${pathname}`);
	});
	return unauthorized;
}

/**
 * Navigate in-app when the sidebar offers the link, so the process-owned Runtime stays
 * unlocked (startup restores an Account locked); otherwise load the route.
 */
async function openRoute(
	page: Page,
	href: string,
	ready: Locator,
): Promise<void> {
	const link = page.locator(`a[href="${href}"]`).first();
	if (await link.isVisible()) {
		await link.click();
		await expect(ready).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		return;
	}
	await gotoRoute(page, href, ready);
}

async function openSettingsTab(
	page: Page,
	tab: "account" | "security" | "devices",
): Promise<void> {
	const trigger = page.getByTestId(`settings-tab-${tab}`);
	await trigger.click();
	await expect(trigger).toHaveAttribute("data-state", "active");
}

test("a Runtime-signed-in session across every signed-in screen answers no request with 401", async ({
	page,
	context,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const unauthorized = recordUnauthorized(context);
	await signIn(page, owner);

	// Dashboard: Vault and Item counts from the Replica, device count through the Runtime.
	await openRoute(page, "/home", page.getByTestId("stat-vaults-value"));
	await expect(page.getByTestId("stat-devices-value")).not.toHaveText("—", {
		timeout: VAULT_READY_TIMEOUT_MS,
	});

	// Settings: identity, Security (ceremony dialogs closed) and Devices.
	await openRoute(page, "/settings", page.getByTestId("settings-tab-account"));
	await openSettingsTab(page, "account");
	await expect(
		page.getByRole("tabpanel").getByText(owner.email, { exact: true }),
	).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await openSettingsTab(page, "security");
	await openSettingsTab(page, "devices");
	await expect(page.getByTestId("device-row").first()).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});

	// Billing: plan, status and Attachment usage.
	await openRoute(
		page,
		"/billing",
		page.getByRole("heading", { name: uiText("billing_page_heading") }),
	);

	// Admin: People, then the audit log.
	await openRoute(
		page,
		"/admin",
		page.getByRole("tab", { name: uiText("admin_console_tab_people") }),
	);
	const activity = page.getByRole("tab", {
		name: uiText("admin_console_tab_activity"),
	});
	await activity.click();
	await expect(activity).toHaveAttribute("data-state", "active");

	// Team: members and settings, rendered only (no avatar upload or removal).
	await openRoute(
		page,
		"/team",
		page.getByRole("tab", { name: uiText("team_page_tab_members") }),
	);
	await openTeamTab(page, "team_page_tab_settings");
	await expect(
		page.getByRole("button", { name: uiText("team_settings_button_edit") }),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });

	// The Team settings tab's reads have answered once its content renders; a Sync event
	// stream stays open, so waiting for network idle would never settle.
	expect(unauthorized).toEqual([]);
});

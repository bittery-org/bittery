import type { Locator, Page } from "@playwright/test";
import {
	expect,
	generateTestUser,
	signIn,
	signUp,
	type TestUser,
	test,
} from "../fixtures/auth";
import { runE2eSql, sqlString } from "../fixtures/e2e-database";
import { uiText } from "../fixtures/messages";
import { gotoRoute, VAULT_READY_TIMEOUT_MS } from "../fixtures/vault";

/**
 * `/home` and the navigation around it: which sidebar entries a role is allowed to see
 * (`src/components/layout/nav-config.ts`), and what the route behind the hidden one does when it is
 * asked for anyway.
 *
 * ONE signup for the whole file, in `beforeAll` on a throwaway context. The role is then moved
 * underneath that one account.
 */

// The last test changes the role of the one shared account.
test.describe.configure({ mode: "serial" });

/** One SRP sign-in plus several full route loads. */
const TEST_BUDGET_MS = 240000;

let user: TestUser;

test.beforeAll(async ({ browser }) => {
	test.setTimeout(300000);
	const context = await browser.newContext();
	try {
		user = await signUp(await context.newPage(), generateTestUser());
	} finally {
		await context.close();
	}
});

/**
 * Move one account's team role.
 *
 * WHY THIS IS SQL: a role other than `owner` can only be minted by signing up
 * through an invitation, which costs a second full signup (see
 * `admin.spec.ts`, which pays for one to prove the *route* guard). The nav
 * filter and the `/admin` guard both read nothing but `auth.me().role`, so
 * writing that column reproduces the state exactly, and the assertions below
 * still run through the real query.
 */
function setTeamRole(email: string, role: "owner" | "admin" | "member"): void {
	const result = runE2eSql(
		`UPDATE "user" SET role = '${role}'::team_role WHERE lower(email) = lower('${sqlString(email)}')`,
	);
	if (result !== "UPDATE 1") {
		throw new Error(
			`Expected exactly one user row for ${email}, psql said: ${result}`,
		);
	}
}

/** The desktop sidebar; the mobile `Sheet` copy is not in the DOM at 1280px. */
function sidebar(page: Page): Locator {
	return page.locator('[data-sidebar="sidebar"]');
}

/** Every navigation entry the sidebar currently renders, top to bottom. */
function navLinks(page: Page): Locator {
	return sidebar(page).locator('[data-sidebar="group-content"] a');
}

/** One stat cell's value, which is the element after its label. */
function statValue(strip: Locator, label: string): Locator {
	return strip
		.getByText(label, { exact: true })
		.locator("xpath=following-sibling::*[1]");
}

function homeGreeting(page: Page): Locator {
	return page.getByRole("heading", {
		name: uiText("dashboard_home_greeting_named", { name: user.name }),
	});
}

async function openHome(page: Page): Promise<void> {
	await gotoRoute(page, "/home", homeGreeting(page));
}

test("/home renders every card a fresh account has, and none it does not", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await openHome(page);

	await expect(
		page.getByText(uiText("dashboard_home_hero_subtitle")),
	).toBeVisible();
	await expect(
		page.getByRole("link", {
			name: uiText("dashboard_home_button_account_settings"),
			exact: true,
		}),
	).toBeVisible();
	await expect(
		page.getByRole("link", {
			name: uiText("dashboard_home_button_open_vaults"),
			exact: true,
		}),
	).toBeVisible();

	// The strip is the only element that carries the Teams label, which is what
	// separates it from the vault card that repeats "Vaults".
	const strip = page.locator("div.grid").filter({
		has: page.getByText(uiText("dashboard_stats_card_teams_title"), {
			exact: true,
		}),
	});
	// Signup creates one Personal vault, no items, and a team of one.
	await expect(
		statValue(strip, uiText("dashboard_stats_card_vaults_title")),
	).toHaveText("1", { timeout: VAULT_READY_TIMEOUT_MS });
	await expect(
		statValue(strip, uiText("dashboard_stats_card_items_title")),
	).toHaveText("0");
	await expect(
		statValue(strip, uiText("dashboard_stats_card_teams_title")),
	).toHaveText("1");
	// The session count is history, not a fact about a fresh account: the signup
	// in `beforeAll` left one behind and every sign-in adds another, including a
	// CI retry of this test. Asserting it resolved to a number is what separates
	// a rendered count from a stuck skeleton.
	await expect(
		statValue(strip, uiText("dashboard_home_devices_title")),
	).toHaveText(/^[1-9][0-9]*$/);

	await expect(
		page.getByRole("heading", {
			name: uiText("dashboard_home_security_title"),
		}),
	).toBeVisible();
	await expect(
		page.getByText(uiText("sentinel_score_gauge_label")),
	).toBeVisible();
	await expect(
		page.getByRole("heading", { name: uiText("dashboard_home_recent_title") }),
	).toBeVisible();
	await expect(
		page.getByText(uiText("dashboard_home_recent_empty")),
	).toBeVisible();
	await expect(
		page.getByRole("heading", {
			name: uiText("dashboard_home_get_desktop_title"),
		}),
	).toBeVisible();
	await expect(
		page.getByRole("heading", {
			name: uiText("dashboard_home_devices_title"),
			exact: true,
		}),
	).toBeVisible();
	await expect(
		page.getByText(uiText("dashboard_home_device_current"), { exact: true }),
	).toBeVisible();

	// Nobody has invited this account, so the invitations card renders nothing at
	// all rather than an empty state.
	await expect(page.getByText(uiText("dashboard_pending_title"))).toHaveCount(
		0,
	);
});

test("an owner sees and opens every page", async ({ page }) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await openHome(page);

	await expect(navLinks(page)).toHaveText([
		uiText("nav_item_dashboard"),
		uiText("nav_item_sentinel"),
		uiText("nav_item_vaults"),
		uiText("nav_item_team"),
		uiText("nav_item_admin"),
		uiText("nav_item_settings"),
	]);
	await gotoRoute(
		page,
		"/security",
		page.getByText(uiText("sentinel_score_gauge_label")),
	);
	await gotoRoute(
		page,
		"/admin",
		page.getByRole("tab", { name: uiText("admin_console_tab_people") }),
	);
	await expect(page).toHaveURL(/\/admin/);
});

test("a member sees no Admin and is led away from it", async ({ page }) => {
	test.setTimeout(TEST_BUDGET_MS);
	setTeamRole(user.email, "member");
	await signIn(page, user);
	await openHome(page);

	await expect(navLinks(page)).toHaveText([
		uiText("nav_item_dashboard"),
		uiText("nav_item_sentinel"),
		uiText("nav_item_vaults"),
		uiText("nav_item_team"),
		uiText("nav_item_settings"),
	]);
	await gotoRoute(
		page,
		"/admin",
		page.getByRole("tab", { name: uiText("team_page_tab_members") }),
	);
	await expect(page).toHaveURL(/\/team$/);
	await gotoRoute(
		page,
		"/security",
		page.getByText(uiText("sentinel_score_gauge_label")),
	);
	await expect(page).toHaveURL(/\/security$/);
});

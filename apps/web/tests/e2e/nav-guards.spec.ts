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
import { gotoRoute } from "../fixtures/vault";

/**
 * The first page and the navigation around it: which places a role is allowed to see, and what the
 * route behind the hidden one does when it is asked for anyway.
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

/** The three places in the header, top left to right. */
function places(page: Page): Locator {
	return page
		.locator("header")
		.getByRole("navigation", { name: uiText("nav_places") })
		.getByRole("link");
}

/** What the account menu leads to. */
async function accountMenu(page: Page): Promise<Locator> {
	await page.getByTestId("user-menu").click();
	const entries = page.getByRole("menuitem");
	await expect(entries.first()).toBeVisible();
	return entries;
}

async function openFirstPage(page: Page): Promise<void> {
	await gotoRoute(page, "/vaults", page.getByText(uiText("welcome")));
}

test("the first page of a new account says what to do, without a dashboard", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await openFirstPage(page);

	const main = page.getByRole("main");
	await expect(
		main.getByRole("button", { name: uiText("item_first") }),
	).toBeVisible();
	await expect(
		main.getByRole("link", { name: uiText("import_items") }),
	).toHaveAttribute("href", "/settings?setting=import");
	// Signup creates one Personal vault, and nobody has invited this account.
	await expect(page.getByTestId("vault-nav-link")).toHaveCount(1);
	await expect(page.getByTestId("invitation-decline-button")).toHaveCount(0);

	// Every way to the first page leads to the list.
	await gotoRoute(page, "/", page.getByText(uiText("welcome")));
	await expect(page).toHaveURL(/\/vaults$/);
});

test("an owner sees and opens every page", async ({ page }) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, user);
	await openFirstPage(page);

	await expect(places(page)).toHaveText([
		uiText("items"),
		uiText("security"),
		uiText("nav_item_team"),
	]);
	await expect(
		(await accountMenu(page)).filter({ hasText: uiText("nav_item_admin") }),
	).toHaveCount(1);
	await page.keyboard.press("Escape");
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
	await openFirstPage(page);

	await expect(places(page)).toHaveText([
		uiText("items"),
		uiText("security"),
		uiText("nav_item_team"),
	]);
	await expect(
		(await accountMenu(page)).filter({ hasText: uiText("nav_item_admin") }),
	).toHaveCount(0);
	await page.keyboard.press("Escape");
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

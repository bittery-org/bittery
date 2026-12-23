import {
	expect,
	submitSignupForm,
	test,
	waitForAppReady,
} from "../fixtures/auth";
import { EMPTY_E2E_DATABASE, runE2eSql } from "../fixtures/e2e-database";
import { uiText } from "../fixtures/messages";
import { memberRow, openTeamPage } from "../fixtures/team";
import { gotoRoute, VAULT_READY_TIMEOUT_MS } from "../fixtures/vault";

/**
 * The first person on a new Server becomes its administrator, and nobody can follow without an
 * Invitation.
 *
 * Every other spec needs a Server that has Accounts, so this one has its own: the page is the same,
 * and its requests go to the second API server of `playwright.config.ts`.
 */

const API_ORIGIN = "http://localhost:3010";
const EMPTY_API_ORIGIN = "http://localhost:3020";

/** Key generation, SRP and PBKDF2 run before any assertion. */
const SIGNUP_BUDGET_MS = 240000;

/** A retry needs an empty Server again. The migrations stay, because the Server is running. */
function emptyServer(): void {
	runE2eSql(
		`DO $$
		DECLARE tables text;
		BEGIN
			SELECT string_agg(format('%I.%I', schemaname, tablename), ', ')
			INTO tables
			FROM pg_tables
			WHERE schemaname = 'public' AND tablename <> '_sqlx_migrations';
			IF tables IS NOT NULL THEN
				EXECUTE 'TRUNCATE TABLE ' || tables || ' RESTART IDENTITY CASCADE';
			END IF;
		END $$;`,
		EMPTY_E2E_DATABASE,
	);
}

test("the first person becomes the administrator and closes the signup", async ({
	page,
	browser,
	testUser,
}) => {
	test.setTimeout(SIGNUP_BUDGET_MS);
	emptyServer();
	const useEmptyServer = (context: ReturnType<typeof page.context>) =>
		context.route(`${API_ORIGIN}/**`, (route) =>
			route.continue({
				url: route.request().url().replace(API_ORIGIN, EMPTY_API_ORIGIN),
			}),
		);
	await useEmptyServer(page.context());

	const form = page.getByTestId("signup-form");
	await gotoRoute(page, "/signup", form);
	await expect(
		page.getByRole("heading", {
			name: uiText("auth_signup_title_create_admin"),
		}),
	).toBeVisible();
	await form.locator("#email").fill(testUser.email);
	await submitSignupForm(page, testUser);
	await page.waitForURL("**/home", { timeout: VAULT_READY_TIMEOUT_MS });
	await waitForAppReady(page);

	await openTeamPage(page);
	await expect(memberRow(page, testUser.email)).toContainText(
		uiText("team_members_role_owner"),
	);
	await page.locator('a[href="/admin"]').first().click();
	await expect(
		page.getByRole("tab", { name: uiText("admin_console_tab_people") }),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });

	const second = await browser.newContext();
	try {
		await useEmptyServer(second);
		const secondPage = await second.newPage();
		await gotoRoute(
			secondPage,
			"/signup",
			secondPage.getByRole("heading", {
				name: uiText("auth_signup_closed_title"),
			}),
		);
		await expect(secondPage.getByTestId("signup-form")).toHaveCount(0);
	} finally {
		await second.close();
	}
});

import { expect, finishSignup, test, waitForAppReady } from "../fixtures/auth";
import { E2E_DOOR_KEY } from "../fixtures/door";
import { EMPTY_E2E_DATABASE, runE2eSql } from "../fixtures/e2e-database";
import { uiText } from "../fixtures/messages";
import { openShareForm } from "../fixtures/sharing";
import { openTeamPage, personRow } from "../fixtures/team";
import {
	createItem,
	createVault,
	gotoRoute,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

/**
 * The first person on a new Server becomes its administrator, and nobody can follow without an
 * Invitation.
 *
 * This Server sends no mail either, so it also shows what the Web then does not offer.
 *
 * Every other spec needs a Server that has Accounts, so this one has its own: the page is the same,
 * and its requests go to the second API server of `playwright.config.ts`.
 */

const WEB_ORIGIN = "http://localhost:3011";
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
		context.route(`${WEB_ORIGIN}/api/**`, (route) =>
			route.continue({
				url: route.request().url().replace(WEB_ORIGIN, EMPTY_API_ORIGIN),
				// The cookie belongs to the other port.
				headers: { ...route.request().headers(), "bittery-door": E2E_DOOR_KEY },
			}),
		);
	await useEmptyServer(page.context());

	// Nobody can sign in on a new Server, so its start page leads to the first Account.
	await gotoRoute(
		page,
		"/",
		page.getByRole("heading", { name: uiText("sign_up_first_title") }),
	);
	await page
		.getByRole("button", { name: uiText("sign_up_first_action") })
		.click();
	await page.locator("#name").fill(testUser.name);
	await page.locator("#email").fill(testUser.email);
	await page.keyboard.press("Enter");
	await page.locator("#password").fill(testUser.password);
	await page.keyboard.press("Enter");
	await finishSignup(page, testUser);
	await page.waitForURL("**/vaults", { timeout: VAULT_READY_TIMEOUT_MS });
	await waitForAppReady(page);

	await openTeamPage(page);
	await expect(personRow(page, testUser.email)).toContainText(
		uiText("team_role_owner"),
	);
	await page.getByTestId("user-menu").click();
	await page
		.getByRole("menuitem", { name: uiText("admin_title"), exact: true })
		.click();
	await expect(
		page.getByRole("heading", { level: 1, name: uiText("admin_title") }),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect(page.getByTestId("admin-mail")).toContainText(
		uiText("admin_mail_not_set_up"),
	);

	await createVault(page, "Shared");
	await createItem(page, "login", async (sheet) => {
		await sheet.locator("#title").fill("Shared without mail");
	});
	// Without mail nobody can get a code, so the choice is not there and the form says why.
	const form = await openShareForm(page);
	await expect(form).toContainText(uiText("share_no_mail"));
	await expect(
		form.getByRole("radio", { name: uiText("share_certain_people") }),
	).toHaveCount(0);

	const second = await browser.newContext();
	try {
		await useEmptyServer(second);
		const secondPage = await second.newPage();
		await gotoRoute(
			secondPage,
			"/signup",
			secondPage.getByRole("heading", {
				name: uiText("sign_up_closed_title"),
			}),
		);
		await expect(secondPage.getByTestId("signup-form")).toHaveCount(0);

		await gotoRoute(
			secondPage,
			"/recover",
			secondPage.getByText(uiText("recover_no_mail_text")),
		);
		await expect(secondPage.locator("#email")).toHaveCount(0);
	} finally {
		await second.close();
	}
});

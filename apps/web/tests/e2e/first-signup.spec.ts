import type { BrowserContext, Page } from "@playwright/test";
import {
	expect,
	finishSignup,
	saveEmergencyKit,
	showKit,
	signIn,
	type TestUser,
	test,
	waitForAppReady,
} from "../fixtures/auth";
import { E2E_DOOR_KEY } from "../fixtures/door";
import {
	EMPTY_E2E_DATABASE,
	runE2eSql,
	sqlString,
} from "../fixtures/e2e-database";
import { uiText } from "../fixtures/messages";
import { openShareForm } from "../fixtures/sharing";
import { openTeamPage, personRow } from "../fixtures/team";
import {
	closeItem,
	createItem,
	createVault,
	expectAllSent,
	gotoRoute,
	itemRow,
	openVault,
	renameItem,
	returnToTab,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

/**
 * What needs a Server of its own: nobody has an Account on it yet, or all of it goes back in time.
 *
 * It sends no mail either, so this also shows what the Web then does not offer. The page is the same as
 * for the other specs, and its requests go to the second API server of `playwright.config.ts`.
 */

const WEB_ORIGIN = "http://localhost:3011";
const EMPTY_API_ORIGIN = "http://localhost:3020";

/** SRP and Argon2id run before any assertion. */
const SIGNUP_BUDGET_MS = 120000;

const sql = (statement: string) => runE2eSql(statement, EMPTY_E2E_DATABASE);

/** What the migrations have written stays, because the Server is running. */
const TABLES = `SELECT tablename AS name FROM pg_tables WHERE schemaname = 'public' AND tablename <> '_sqlx_migrations'`;

/** Each test starts on a Server without an Account. */
test.beforeEach(({ page }) => {
	sql(`DO $$ BEGIN
		EXECUTE (SELECT 'TRUNCATE TABLE ' || string_agg(quote_ident(name), ', ') || ' RESTART IDENTITY CASCADE'
			FROM (${TABLES}) t WHERE name <> 'sync_history');
	END $$`);
	return useEmptyServer(page.context());
});

const useEmptyServer = (context: BrowserContext) =>
	context.route(`${WEB_ORIGIN}/api/**`, (route) =>
		route.continue({
			url: route.request().url().replace(WEB_ORIGIN, EMPTY_API_ORIGIN),
			// The cookie belongs to the other port.
			headers: { ...route.request().headers(), "bittery-door": E2E_DOOR_KEY },
		}),
	);

/** Nobody can sign in on a new Server, so its start page leads to the first Account. */
async function signUpFirst(page: Page, user: TestUser): Promise<TestUser> {
	await gotoRoute(
		page,
		"/",
		page.getByRole("heading", { name: uiText("sign_up_first_title") }),
	);
	await page
		.getByRole("button", { name: uiText("sign_up_first_action") })
		.click();
	await page.locator("#name").fill(user.name);
	await page.locator("#email").fill(user.email);
	await page.keyboard.press("Enter");
	await page.locator("#password").fill(user.password);
	await page.keyboard.press("Enter");
	const registered = await finishSignup(page, user);
	await page.waitForURL("**/vaults", { timeout: VAULT_READY_TIMEOUT_MS });
	await waitForAppReady(page);
	return registered;
}

test("the first person becomes the administrator and closes the signup", async ({
	page,
	browser,
	testUser,
}) => {
	test.setTimeout(SIGNUP_BUDGET_MS);
	await signUpFirst(page, testUser);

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
	// Without mail the explanation wraps, even on a computer.
	const mail = page.getByTestId("admin-mail");
	const explanation = mail.getByText(uiText("admin_mail_not_set_up"));
	await expect(explanation).toBeVisible();
	const title = await mail.getByRole("heading").boundingBox();
	const detail = await explanation.boundingBox();
	const row = await mail.boundingBox();
	if (!title || !detail || !row) throw new Error("Missing mail settings");
	expect(detail.y).toBeGreaterThanOrEqual(title.y + title.height);
	expect(detail.y + detail.height).toBeLessThanOrEqual(row.y + row.height);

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
	} finally {
		await second.close();
	}
});

test("without mail the Recovery Key alone brings somebody back who forgot the master password", async ({
	page,
	browser,
	testUser,
}) => {
	test.setTimeout(SIGNUP_BUDGET_MS * 2);
	const user = await signUpFirst(page, testUser);
	const vaultId = await createVault(page, "Household");
	await createItem(page, "login", (sheet) =>
		sheet.locator("#title").fill("Bank"),
	);
	await closeItem(page);
	await expectAllSent(page);

	const another = await browser.newContext();
	try {
		await useEmptyServer(another);
		const page = await another.newPage();
		await gotoRoute(page, "/recover", page.locator("#email"));
		// Nothing here speaks of a code that never comes.
		await expect(page.getByTestId("recover-email-form")).toContainText(
			uiText("outside_continue"),
		);
		await expect(
			page.getByText(uiText("recover_email_text_no_mail")),
		).toBeVisible();
		await page.locator("#email").fill(user.email);
		await page.keyboard.press("Enter");

		const key = page.locator("#recoveryKey");
		await key.fill("R1-ABCDEF-GHIJKL-MNOPQ-RSTUV-WXYZ2-BCDEF-GHIJK");
		await page.keyboard.press("Enter");
		await expect(page.getByRole("alert")).toHaveText(
			uiText("recover_key_rejected"),
		);
		await key.fill(user.recoveryKey ?? "");
		await page.keyboard.press("Enter");
		await page.locator("#password").fill(`${user.password}-new`);
		await page.keyboard.press("Enter");
		const kit = await saveEmergencyKit(page);
		expect(kit.recoveryKey).not.toBe(user.recoveryKey);
		await showKit(page, kit.secretKey);
		await page.waitForURL("**/vaults", { timeout: VAULT_READY_TIMEOUT_MS });
		await waitForAppReady(page);
		await openVault(page, vaultId);
		await expect(itemRow(page, "Bank")).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
	} finally {
		await another.close();
	}
});

/** Keeps a copy of everything on the Server. */
function backUp(): void {
	sql(`DO $$ DECLARE name text; BEGIN
		DROP SCHEMA IF EXISTS backup CASCADE;
		CREATE SCHEMA backup;
		FOR name IN ${TABLES} LOOP
			EXECUTE format('CREATE TABLE backup.%I AS TABLE public.%I', name, name);
		END LOOP;
	END $$`);
}

/** Does to the database what `restore_database` in `deploy/docker/bittery` does. */
function restore(): void {
	sql(`DO $$ DECLARE name text; BEGIN
		-- A row can come before the one that it belongs to.
		SET LOCAL session_replication_role = replica;
		FOR name IN ${TABLES} LOOP
			EXECUTE format('DELETE FROM public.%I', name);
			EXECUTE format('INSERT INTO public.%I SELECT * FROM backup.%I', name, name);
		END LOOP;
		PERFORM setval('sync_event_seq_seq', (SELECT max(seq) FROM sync_event));
		UPDATE sync_history SET id = DEFAULT;
		DELETE FROM session;
		DROP SCHEMA backup CASCADE;
	END $$`);
}

test("a Device signs in again after a restore and brings back what only it still has", async ({
	page,
	browser,
	testUser,
}) => {
	test.setTimeout(SIGNUP_BUDGET_MS);
	const user = await signUpFirst(page, testUser);
	const vaultId = await createVault(page, "Household");
	await createItem(page, "login", (sheet) =>
		sheet.locator("#title").fill("Bank"),
	);
	await closeItem(page);
	const stored = () =>
		sql(
			`SELECT 'items=' || count(*) || ' version=' || max(version) || ';' FROM item WHERE vault_id = '${sqlString(vaultId)}'`,
		);
	await expect.poll(stored).toContain("items=1 version=1;");
	backUp();
	await renameItem(page, "Bank", "Bank of today");
	await closeItem(page);
	await expect.poll(stored).toContain("items=1 version=2;");
	await expectAllSent(page);

	restore();
	expect(stored()).toContain("items=1 version=1;");
	await returnToTab(page);
	const ended = page.getByTestId("session-ended-notice");
	await ended.getByRole("button").click({ timeout: VAULT_READY_TIMEOUT_MS });
	const password = page.locator("#session-ended-password");
	await password.fill(user.password);
	await password.press("Enter");
	await expect(ended).toBeEmpty({ timeout: VAULT_READY_TIMEOUT_MS });

	const notice = page.getByTestId("unsaved-changes-notice");
	await expect(notice).toContainText(uiText("newer_title"), {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	// Nothing goes to the Server before somebody has decided.
	expect(stored()).toContain("items=1 version=1;");
	await notice.getByRole("button", { name: uiText("newer_save") }).click();
	await expect(notice).toBeEmpty({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect.poll(stored).toContain("items=1 version=2;");
	await expect(itemRow(page, "Bank of today")).toBeVisible();

	const second = await browser.newContext();
	try {
		await useEmptyServer(second);
		const secondPage = await second.newPage();
		await signIn(secondPage, user);
		await openVault(secondPage, vaultId);
		await expect(itemRow(secondPage, "Bank of today")).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await expect(secondPage.getByTestId("item-row")).toHaveCount(1);
	} finally {
		await second.close();
	}
});

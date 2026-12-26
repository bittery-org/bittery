import type { Locator, Page } from "@playwright/test";
import { nanoid } from "nanoid";
import {
	enterCredentials,
	expect,
	generateTestLoginItem,
	generateTestUser,
	signIn,
	signUp,
	signUpFromInvite,
	type TestUser,
	test,
} from "../fixtures/auth";
import { runE2eSql, sqlString } from "../fixtures/e2e-database";
import { mailOutboxNow, waitForMail } from "../fixtures/mail-outbox";
import { uiText } from "../fixtures/messages";
import {
	inviteMember,
	openPerson,
	openTeamPage,
	personRow,
} from "../fixtures/team";
import {
	createItem,
	createVault,
	expectAllSent,
	gotoRoute,
	returnToTab,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

/**
 * The administration at `/admin`: who did what and when, the test mail, and the guard that keeps
 * everyone else out. What an admin sees about one person stands at that person in the Team.
 *
 * ONE signup for the whole file, in `beforeAll` on a throwaway context, plus one for the member in the
 * last test.
 */

/** One SRP sign-in plus the console's own queries. */
const TEST_BUDGET_MS = 180000;

/** A sign-in, an invitation, and a second full signup behind it. */
const SECOND_ACCOUNT_BUDGET_MS = 480000;

let owner: TestUser;

test.beforeAll(async ({ browser }) => {
	test.setTimeout(300000);
	const context = await browser.newContext();
	try {
		owner = await signUp(await context.newPage(), generateTestUser());
	} finally {
		await context.close();
	}
});

const openAdmin = (page: Page): Promise<void> =>
	gotoRoute(
		page,
		"/admin",
		page.getByRole("heading", { level: 1, name: uiText("admin_title") }),
	);

/**
 * Every 401 the page receives from the Server, including the Runtime Worker's requests.
 * After Runtime Sign-in the console reads only through the Runtime, which owns the Session,
 * so there must be none (ticket 113).
 */
function recordUnauthorized(page: Page): string[] {
	const unauthorized: string[] = [];
	page.on("response", (response) => {
		const path = new URL(response.url()).pathname;
		if (response.status() === 401 && path.startsWith("/api/"))
			unauthorized.push(`${response.request().method()} ${path}`);
	});
	return unauthorized;
}

/** An event, addressed by the words that say what happened. */
const eventRow = (page: Page, words: string): Locator =>
	page.getByTestId("event-row").filter({ hasText: words });

/** Limits the list to one kind of event. */
async function showOnly(
	page: Page,
	before: Parameters<typeof uiText>[0],
	kind: Parameters<typeof uiText>[0],
): Promise<void> {
	await page.getByRole("button", { name: uiText(before), exact: true }).click();
	await page.getByRole("menuitemradio", { name: uiText(kind) }).click();
}

test("the administration lists events in words, filters them, and says exactly when and from where", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	for (let tries = 0; tries < 2; tries++) {
		await page.goto("/login");
		await enterCredentials(page, {
			...owner,
			password: `${owner.password}-wrong`,
		});
		await expect(page.getByRole("alert")).toHaveText(uiText("sign_in_wrong"), {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
	}
	await signIn(page, owner);

	// What happens in a personal Vault is nobody else's business.
	const personalName = `Diary ${nanoid(6)}`;
	const personalLogin = generateTestLoginItem();
	await createVault(page, personalName);
	await createItem(page, "login", async (sheet) => {
		await sheet.locator("#title").fill(personalLogin.title);
	});
	const vaultName = `Admin vault ${nanoid(6)}`;
	await createVault(page, vaultName, { type: "team" });
	const login = generateTestLoginItem();
	await createItem(page, "login", async (sheet) => {
		await sheet.locator("#title").fill(login.title);
		await sheet.locator("#username").fill(login.username);
		await sheet.locator("#password").fill(login.password);
	});
	await expectAllSent(page);
	// The Team sees what a Member does from joining on, and the signup was just now.
	runE2eSql(
		`UPDATE "user" SET team_joined_at = team_joined_at - interval '1 hour' WHERE email = '${sqlString(owner.email)}'`,
	);

	const unauthorized = recordUnauthorized(page);
	// The Server knows no name of an Item. This Device puts it there, and no answer carries it.
	const answers: string[] = [];
	page.on("response", async (response) => {
		if (/\/audit/.test(response.url()))
			answers.push(await response.text().catch(() => ""));
	});
	await openAdmin(page);
	const vault = uiText("event_quoted", { name: vaultName });
	const vaultShared = eventRow(page, uiText("event_vault_updated", { vault }));
	const itemCreated = eventRow(
		page,
		uiText("event_item_created", {
			item: uiText("event_item_in", { title: login.title, vault }),
		}),
	);
	await expect(itemCreated).toHaveCount(1, { timeout: VAULT_READY_TIMEOUT_MS });
	await expect(itemCreated).toContainText(owner.name);
	await expect(vaultShared).toHaveCount(1);
	for (const words of [personalName, personalLogin.title])
		await expect(eventRow(page, words)).toHaveCount(0);
	expect(answers.length).toBeGreaterThan(0);
	expect(answers.join()).not.toContain(login.title);

	await showOnly(page, "admin_all_events", "admin_only_vaults");
	await expect(itemCreated).toHaveCount(0, { timeout: VAULT_READY_TIMEOUT_MS });
	await expect(vaultShared).toHaveCount(1);
	await expect(eventRow(page, personalName)).toHaveCount(0);

	const failed = eventRow(
		page,
		uiText("event_sign_ins_failed", { count: "2" }),
	);
	await showOnly(page, "admin_only_vaults", "admin_failed_only");
	await expect(failed).toHaveCount(1, { timeout: VAULT_READY_TIMEOUT_MS });
	await expect(page.getByTestId("event-row")).toHaveCount(1);
	await showOnly(page, "admin_failed_only", "admin_only_sign_ins");
	await expect(eventRow(page, uiText("event_signed_in"))).not.toHaveCount(0, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(vaultShared).toHaveCount(0);

	await failed.getByRole("button").first().click();
	const card = page.getByTestId("event-card");
	await expect(card.getByTestId("event-moment")).toHaveCount(1);
	await expect(card).toContainText(uiText("admin_where_from"));
	await expect(card).toContainText("127.0.0.1");
	await expect(card).toContainText("Chrome");
	expect(unauthorized).toEqual([]);
});

test("an admin sends a test mail to their own address", async ({ page }) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, owner);
	await openAdmin(page);
	const since = mailOutboxNow();

	await page
		.getByRole("button", { name: uiText("admin_mail_send_test") })
		.click();

	await expect(page.getByText(uiText("admin_mail_test_sent"))).toBeVisible();
	await waitForMail({ purpose: "test_mail", email: owner.email, since });
});

test("an admin sees where a member is signed in, and that member is led away from /admin", async ({
	page,
	browser,
}) => {
	test.setTimeout(SECOND_ACCOUNT_BUDGET_MS);
	await signIn(page, owner);
	await openTeamPage(page);

	const invitee = generateTestUser();
	const inviteUrl = await inviteMember(page, invitee.email);

	const memberContext = await browser.newContext();
	try {
		const memberPage = await memberContext.newPage();
		await signUpFromInvite(memberPage, inviteUrl, invitee);

		const unauthorized = recordUnauthorized(page);
		// The open Team page learns of it when somebody comes back to the tab.
		await returnToTab(page);
		await expect(personRow(page, invitee.email)).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		const card = await openPerson(page, invitee.email);
		// A new Member shares no Vault and has made no link, but is signed in once.
		await expect(card).toContainText(uiText("person_no_vault"));
		const devices = card.getByTestId("person-devices");
		await devices.getByRole("button").click();
		await expect(devices.getByRole("listitem")).toHaveCount(1);
		await expect(card.getByTestId("person-links")).toContainText(
			uiText("person_no_link"),
		);
		expect(unauthorized).toEqual([]);

		await gotoRoute(
			memberPage,
			"/admin",
			memberPage.getByTestId("person-row").first(),
		);
		await expect(memberPage).toHaveURL(/\/team$/);
		// What an admin sees about others is not for a Member.
		await openPerson(memberPage, owner.email);
		await expect(memberPage.getByTestId("person-devices")).toHaveCount(0);
	} finally {
		await memberContext.close();
	}
});

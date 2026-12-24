/**
 * Auth fixtures for the web E2E suite: unique test data plus signup / sign-in /
 * sign-out helpers that drive the real DOM, so a spec never has to know the
 * shape of the auth forms.
 */
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import { constants, inflateSync } from "node:zlib";
import { test as base, expect, type Page } from "@playwright/test";
import { nanoid } from "nanoid";
import { runE2eSql, sqlString } from "./e2e-database";
import { uiText } from "./messages";
import { appShell, gotoRoute, VAULT_READY_TIMEOUT_MS } from "./vault";

/**
 * Test user credentials interface
 */
export interface TestUser {
	email: string;
	password: string;
	secretKey: string;
	/** From the Emergency Kit of the signup. */
	recoveryKey?: string;
	name: string;
	organizationName: string;
}

/**
 * Generate a unique test user for isolation.
 *
 * The email must stay unique - every test has an Account and a Team of its own.
 *
 * The address is lowercased because signup lowercases it before storing it, and
 * anything the server hands back - `data-member-email`, an invitation row - is
 * then matched by exact-value CSS selectors that would miss the original case.
 */
export function generateTestUser(): TestUser {
	const uniqueId = nanoid(8);
	return {
		email: `e2e-test-${uniqueId.toLowerCase()}@test.bittery.com`,
		password: "TestPassword123!@#",
		secretKey: "", // Will be captured during signup
		name: `E2E Test User ${uniqueId}`,
		organizationName: `Test Org ${uniqueId}`,
	};
}

/**
 * Test item data for vault operations
 */
export interface TestLoginItem {
	title: string;
	url: string;
	username: string;
	password: string;
	notes?: string;
}

export interface TestSecureNote {
	title: string;
	note: string;
}

export interface TestCreditCard {
	title: string;
	cardholderName: string;
	cardNumber: string;
	expiryDate: string;
	cvv: string;
}

/**
 * Generate test item data
 */
export function generateTestLoginItem(): TestLoginItem {
	const uniqueId = nanoid(6);
	return {
		title: `Test Login ${uniqueId}`,
		url: `https://test-${uniqueId}.example.com`,
		username: `testuser_${uniqueId}`,
		password: `TestPass_${uniqueId}!@#`,
		notes: `Test notes for login item ${uniqueId}`,
	};
}

export function generateTestSecureNote(): TestSecureNote {
	const uniqueId = nanoid(6);
	return {
		title: `Test Secure Note ${uniqueId}`,
		note: `This is a secure note content for testing. ID: ${uniqueId}\n\nMulti-line content is supported.`,
	};
}

export function generateTestCreditCard(): TestCreditCard {
	const uniqueId = nanoid(6);
	return {
		title: `Test Credit Card ${uniqueId}`,
		cardholderName: "Test Cardholder",
		cardNumber: "4111111111111111", // Test Visa number
		expiryDate: "12/28",
		cvv: "123",
	};
}

/**
 * Vite's first paint of an auth route is slow enough to trip the default
 * expect timeout on a cold dev server.
 */
const COLD_START_TIMEOUT_MS = 60000;

export async function waitForAppReady(page: Page): Promise<void> {
	await expect(appShell(page)).toBeVisible({ timeout: COLD_START_TIMEOUT_MS });
}

/** The two keys that only the Emergency Kit shows. */
export interface EmergencyKit {
	secretKey: string;
	recoveryKey: string;
}

/**
 * Saves the Emergency Kit and reads the keys from the PDF, as a person has to: the app shows them only
 * this once.
 */
export async function saveEmergencyKit(page: Page): Promise<EmergencyKit> {
	const { secretKey, recoveryKey } = readSheet(await saveSheet(page));
	if (!secretKey || !recoveryKey)
		throw new Error("The Emergency Kit does not show both keys");
	return { secretKey, recoveryKey };
}

/** Saves the sheet that is shown, and answers the file. */
export async function saveSheet(page: Page): Promise<Buffer> {
	const button = page.getByTestId("kit-download");
	await expect(button).toBeEnabled({ timeout: COLD_START_TIMEOUT_MS });
	const [download] = await Promise.all([
		page.waitForEvent("download"),
		button.click(),
	]);
	expect(download.suggestedFilename()).toBe("bittery-emergency-kit.pdf");
	return readFile(await download.path());
}

/** What somebody reads on the printed sheet. A key that has two lines goes on behind its hyphen. */
export function readSheet(pdf: Buffer): Partial<EmergencyKit> {
	const file = pdf.toString("latin1");
	const words = [...file.matchAll(/stream\r?\n([\s\S]*?)\r?\nendstream/g)]
		.map(([, stream = ""]) => {
			try {
				// A stream may end in what looks like the line break behind it, and then misses it here.
				return inflateSync(Buffer.from(stream, "latin1"), {
					finishFlush: constants.Z_SYNC_FLUSH,
				}).toString("latin1");
			} catch {
				return "";
			}
		})
		.flatMap((content) => [...content.matchAll(/<([0-9A-F]+)> Tj/g)])
		.map(([, hex = ""]) => Buffer.from(hex, "hex").toString("latin1"));
	const printed = words.join("\n").replaceAll("-\n", "-");
	const secretKey = /^A3(-[A-Z2-7]{6}){2}(-[A-Z2-7]{5}){3}$/m.exec(
		printed,
	)?.[0];
	const recoveryKey = /^R1(-[A-Z2-7]{6}){2}(-[A-Z2-7]{5}){5}$/m.exec(
		printed,
	)?.[0];
	return { secretKey, recoveryKey };
}

/**
 * A Team without members and the link that makes `email` its owner.
 *
 * WHY THIS IS SQL: nobody gets an Account without an Invitation, and in the product
 * only the member of a Team can send one, which would put every test into the
 * same Team. Here each Account gets its own, so no test sees another's.
 */
export function createInvitation(email: string, teamName: string): string {
	const token = nanoid(32);
	const team = `team_e2e_${nanoid(12)}`;
	const tokenHash = createHash("sha256").update(token).digest("hex");
	runE2eSql(
		`INSERT INTO "user" (id, name, email, srp_salt, srp_verifier, public_key, encrypted_private_key, kdf_algorithm, kdf_iterations, kdf_schema_version)
			VALUES ('user_e2e_founder', 'Founder', 'founder@test.bittery.com', '', '', '', '', 'pbkdf2-sha256', 600000, 1)
			ON CONFLICT DO NOTHING;
		INSERT INTO team (id, name, owner_id, type)
			VALUES ('${team}', '${sqlString(teamName)}', 'user_e2e_founder', 'organization');
		INSERT INTO team_invitation (id, team_id, email, role, invited_by_id, token_hash, expires_at)
			VALUES ('invitation_${team}', '${team}', '${sqlString(email)}', 'owner', 'user_e2e_founder', '${tokenHash}', now() + interval '1 day');`,
	);
	return `/invite/${token}`;
}

/** Sign an account up through the link of an invitation. It ends on the team page. */
export async function signUpFromInvite(
	page: Page,
	inviteUrl: string,
	invitee: TestUser,
	/** Runs before the Account exists, for tests that must be able to delete it whatever happens. */
	onKitSaved?: (invitee: TestUser) => Promise<void>,
): Promise<TestUser> {
	await openInvitedSignup(page, inviteUrl);
	await expect(page.getByText(invitee.email)).toBeVisible();
	const registered = await submitSignupForm(page, invitee, onKitSaved);
	await page.waitForURL("**/team", { timeout: VAULT_READY_TIMEOUT_MS });
	await waitForAppReady(page);
	return registered;
}

/** Accept an Invitation without an Account, up to the first questions. */
export async function openInvitedSignup(
	page: Page,
	inviteUrl: string,
): Promise<void> {
	const accept = page.getByRole("button", { name: uiText("invite_accept") });
	await gotoRoute(page, inviteUrl, accept);
	await accept.click();
	await expect(page.getByTestId("signup-form")).toBeVisible();
}

/** Fill in what an invited person is asked for, save the kit and create the Account. */
export async function submitSignupForm(
	page: Page,
	user: TestUser,
	onKitSaved?: (user: TestUser) => Promise<void>,
): Promise<TestUser> {
	await page.locator("#name").fill(user.name);
	await page.locator("#password").fill(user.password);
	await page.keyboard.press("Enter");
	return finishSignup(page, user, onKitSaved);
}

/** Shows that the kit is at hand, as Bittery asks after the download. */
export async function showKit(page: Page, secretKey: string): Promise<void> {
	await page.locator("#last-characters").fill(secretKey.slice(-5));
	await page.getByTestId("kit-done").click();
}

/** The last step of every signup: the Emergency Kit first, and then the Account. */
export async function finishSignup(
	page: Page,
	user: TestUser,
	onKitSaved?: (user: TestUser) => Promise<void>,
): Promise<TestUser> {
	const registered = { ...user, ...(await saveEmergencyKit(page)) };
	await onKitSaved?.(registered);
	await showKit(page, registered.secretKey);
	return registered;
}

/**
 * Sign an account up that owns a team of its own, and land on the list of all Items.
 *
 * Returns the same user object with the keys of the Emergency Kit filled in, so the
 * caller can sign back in later - after a sign out the local copy is gone for good.
 */
export async function signUp(
	page: Page,
	user: TestUser = generateTestUser(),
): Promise<TestUser> {
	const registered = await signUpFromInvite(
		page,
		createInvitation(user.email, user.organizationName),
		user,
	);
	const owned = runE2eSql(
		`UPDATE team SET owner_id = u.id FROM "user" u WHERE u.team_id = team.id AND u.email = '${sqlString(user.email)}'`,
	);
	if (owned !== "UPDATE 1")
		throw new Error(`Expected one team for ${user.email}: ${owned}`);
	await page.locator('.app-column a[href="/vaults"]').click();
	await page.waitForURL("**/vaults");
	return registered;
}

/** The three questions of a sign-in, one after the other. What comes of it is for the test. */
export async function enterCredentials(
	page: Page,
	{ email, secretKey, password }: Omit<TestUser, "name" | "organizationName">,
): Promise<void> {
	const emailInput = page.getByTestId("signin-form").locator("#email");
	await expect(emailInput).toBeVisible({ timeout: COLD_START_TIMEOUT_MS });
	await emailInput.fill(email);
	await emailInput.press("Enter");
	await page.locator("#secretKey").fill(secretKey);
	await page.locator("#secretKey").press("Enter");
	await page.locator("#password").fill(password);
	await page.locator("#password").press("Enter");
}

/**
 * Full sign-in with email, Secret Key and master password.
 *
 * A context that still knows the Account asks only for the master password - use a fresh browser
 * context, or `signOut()` first.
 */
export async function signIn(page: Page, user: TestUser): Promise<void> {
	if (!user.secretKey) {
		throw new Error(
			"signIn() needs a Secret Key; use the user object returned by signUp().",
		);
	}

	await page.goto("/login");
	await enterCredentials(page, user);
	await page.waitForURL("**/vaults", { timeout: COLD_START_TIMEOUT_MS });
	await waitForAppReady(page);
}

/**
 * Sign out from the account menu. On web this also removes the account
 * from the device, so the next sign-in is a full one.
 */
export async function signOut(page: Page): Promise<void> {
	await page.getByTestId("user-menu").click();
	await page.getByTestId("sign-out-button").click();
	await expect(page.getByTestId("log-out-dialog")).toBeVisible();
	await page.getByTestId("log-out-confirm").click();
	await page.waitForURL("**/login", { timeout: COLD_START_TIMEOUT_MS });
}

/** The number of Vaults that Desktop and the Extension open. */
export async function vaultsOpenedByTypeScript(
	page: Page,
	user: TestUser,
): Promise<number> {
	return page.evaluate(
		async ({ module, user }) => {
			const device = (await import(
				module
			)) as typeof import("./typescript-device.browser");
			return device.openEveryKey(user);
		},
		{
			module: `/@fs${resolve(import.meta.dirname, "typescript-device.browser.ts")}`,
			user,
		},
	);
}

/**
 * Extended test with Bittery-specific fixtures
 */
export const test = base.extend<{ testUser: TestUser }>({
	// Playwright reads the first parameter's destructuring pattern to work out a
	// fixture's dependencies, so it must literally be a destructuring pattern.
	// A named parameter (`_fixtures`) makes Playwright reject the whole file at
	// load time ("First argument must use the object destructuring pattern"),
	// which collects zero tests from every spec that imports this module.
	// biome-ignore lint/correctness/noEmptyPattern: required by Playwright for a fixture with no dependencies
	testUser: async ({}, use) => {
		await use(generateTestUser());
	},
});

export { expect } from "@playwright/test";

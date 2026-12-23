/**
 * Auth fixtures for the web E2E suite: unique test data plus signup / sign-in /
 * sign-out helpers that drive the real DOM, so a spec never has to know the
 * shape of the auth forms.
 */
import { createHash } from "node:crypto";
import { readFile } from "node:fs/promises";
import { resolve } from "node:path";
import {
	test as base,
	type Download,
	expect,
	type Locator,
	type Page,
} from "@playwright/test";
import { nanoid } from "nanoid";
import { runE2eSql, sqlString } from "./e2e-database";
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
 * Saves the Emergency Kit and reads the keys from it, as a person has to: the app shows them nowhere
 * else. Without the PDF library the app writes the kit as text, which a test can read.
 */
export async function saveEmergencyKit(
	page: Page,
	button: Locator,
): Promise<EmergencyKit> {
	await page.route(/pdf-lib/, (route) => route.abort());
	await expect(button).toBeEnabled({ timeout: COLD_START_TIMEOUT_MS });
	const [download] = await Promise.all([
		page.waitForEvent("download"),
		button.click(),
	]);
	await page.unroute(/pdf-lib/);
	return readEmergencyKit(download);
}

async function readEmergencyKit(download: Download): Promise<EmergencyKit> {
	expect(download.suggestedFilename()).toBe("bittery-emergency-kit.txt");
	const kit = await readFile(await download.path(), "utf8");
	const key = (label: string) =>
		new RegExp(`^${label}: (\\S+)$`, "m").exec(kit)?.[1] ?? "";
	const keys = {
		secretKey: key("SECRET KEY"),
		recoveryKey: key("RECOVERY KEY"),
	};
	expect(keys.secretKey).toMatch(/^A3-/);
	expect(keys.recoveryKey).toMatch(/^R1-/);
	return keys;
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
	const form = page.getByTestId("signup-form");
	await gotoRoute(page, inviteUrl, form);
	await expect(form.locator("#email")).toHaveValue(invitee.email);
	const registered = await submitSignupForm(page, invitee, onKitSaved);
	await page.waitForURL("**/team", { timeout: VAULT_READY_TIMEOUT_MS });
	await waitForAppReady(page);
	return registered;
}

/** Everything of the signup form but the address, which an invitation fixes. */
export async function submitSignupForm(
	page: Page,
	user: TestUser,
	onKitSaved?: (user: TestUser) => Promise<void>,
): Promise<TestUser> {
	const form = page.getByTestId("signup-form");
	await form.locator("#name").fill(user.name);
	await form.locator("#password").fill(user.password);
	const kit = await saveEmergencyKit(
		page,
		page.getByTestId("emergency-kit-download-button"),
	);
	const registered = { ...user, ...kit };
	await onKitSaved?.(registered);
	await page.getByTestId("signup-submit-button").click();
	return registered;
}

/**
 * Sign an account up that owns a team of its own, and land on `/home`.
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
	await page.locator('a[href="/home"]').first().click();
	await page.waitForURL("**/home");
	return registered;
}

/**
 * Full sign-in with email, Secret Key and master password.
 *
 * A context that still holds quick-unlock material renders the one-field
 * "Welcome back" form instead, which has no Secret Key input - use a fresh
 * browser context, or `signOut()` first.
 */
export async function signIn(page: Page, user: TestUser): Promise<void> {
	if (!user.secretKey) {
		throw new Error(
			"signIn() needs a Secret Key; use the user object returned by signUp().",
		);
	}

	await page.goto("/login");
	const secretKeyInput = page.locator("#secretKey");
	await expect(secretKeyInput).toBeVisible({ timeout: COLD_START_TIMEOUT_MS });

	await page.locator("#email").fill(user.email);
	await secretKeyInput.fill(user.secretKey);
	await page.locator("#password").fill(user.password);
	await page.getByRole("button", { name: "Sign In", exact: true }).click();

	await page.waitForURL("**/home", { timeout: COLD_START_TIMEOUT_MS });
	await waitForAppReady(page);
}

/**
 * Sign out from the sidebar user menu. On web this also removes the account
 * from the device, so the next sign-in is a full one.
 */
export async function signOut(page: Page): Promise<void> {
	await page.getByTestId("user-menu").click();
	await page.getByTestId("sign-out-button").click();
	await expect(page.getByTestId("log-out-dialog")).toBeVisible();
	await page.getByTestId("log-out-confirm").click();
	await page.waitForURL("**/login", { timeout: COLD_START_TIMEOUT_MS });
}

/** The number of Vaults that the TypeScript crypto of Desktop and the Extension opens. */
export async function vaultsOpenedByTypeScript(
	page: Page,
	user: TestUser,
): Promise<number> {
	return page.evaluate(
		async ({ module, user }) => {
			const device = (await import(
				module
			)) as typeof import("./native-member-device");
			return device.openWithTypeScriptCrypto(user);
		},
		{
			module: `/@fs${resolve(import.meta.dirname, "native-member-device.ts")}`,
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

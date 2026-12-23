/**
 * Auth fixtures for the web E2E suite: unique test data plus signup / sign-in /
 * sign-out helpers that drive the real DOM, so a spec never has to know the
 * shape of the auth forms.
 */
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
import { mailOutboxNow, waitForCode } from "./mail-outbox";
import { uiText } from "./messages";
import { appShell, gotoRoute } from "./vault";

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
 * The email must stay per-run unique - do not replace it with a fixed fixture
 * address. Signup-code verification keeps a *lifetime* wrong-code counter keyed
 * on the email hash which requesting a fresh code deliberately does not reset
 * (`RATE_LIMIT_SIGNUP_VERIFY_MAX`, see apps/server/src/services/rate_limit.rs),
 * so a reused address accumulates failures across runs until it is locked out.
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

/** Cloud plan tile a signup starts from. */
export type SignUpPlan = "free" | "personal" | "family" | "team";

export interface SignUpOptions {
	/**
	 * Passed as `?plan=`, which skips the plan-selection step entirely - except
	 * for `team`, which has to walk that step to name the team.
	 */
	plan?: SignUpPlan;
	/** Budget for the whole flow; WASM key generation and SRP dominate it. */
	timeoutMs?: number;
}

/** The Team tile's name in `packages/shared/src/pricing.ts`. */
const TEAM_PLAN_NAME = "Team";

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

/** Unlocks the Account after a new document, for example on the way back from the checkout. */
async function unlock(page: Page, user: TestUser): Promise<void> {
	const password = page.locator("#password");
	await expect(password).toBeVisible({ timeout: COLD_START_TIMEOUT_MS });
	await password.fill(user.password);
	await password.press("Enter");
}

/**
 * Reads the Secret Key of a transitional browser Account. Only the Settings dialogs that still
 * run in TypeScript write one. Key scheme: `packages/storage/src/keys.ts`.
 */
export async function readSecretKey(page: Page): Promise<string> {
	const deadline = Date.now() + 15000;
	for (;;) {
		const secretKey = await page.evaluate(() => {
			const suffix = "_secret_key";
			const stored = Object.keys(localStorage)
				.filter((key) => key.startsWith("bittery_account_"))
				.filter((key) => key.endsWith(suffix))
				.map((key) => ({
					accountId: key.slice("bittery_account_".length, -suffix.length),
					value: localStorage.getItem(key),
				}))
				.filter((entry): entry is { accountId: string; value: string } =>
					Boolean(entry.value),
				);
			if (stored.length === 0) {
				return null;
			}
			// A full sign-in mints a fresh accountId and leaves the previous
			// account's Secret Key behind, so the active pointer decides; the
			// single-entry fallback only covers a pointer that has not caught up.
			const activeAccountId = localStorage.getItem("bittery_active_account");
			const active = stored.find(
				(entry) => entry.accountId === activeAccountId,
			);
			if (active) {
				return active.value;
			}
			return stored.length === 1 ? (stored[0]?.value ?? null) : null;
		});
		if (secretKey) {
			return secretKey;
		}
		if (Date.now() >= deadline) {
			const keys = await page.evaluate(() => Object.keys(localStorage));
			throw new Error(
				`No Secret Key in localStorage - signup did not finish, or several accounts are stored and none is the active one.\nlocalStorage keys: ${JSON.stringify(keys, null, 2)}`,
			);
		}
		await page.waitForTimeout(250);
	}
}

/**
 * Complete cloud signup and land on `/home`.
 *
 * Returns the same user object with `secretKey` filled in, so the caller can
 * sign back in later - after a sign out the local copy is gone for good.
 */
export async function signUp(
	page: Page,
	user: TestUser = generateTestUser(),
	options: SignUpOptions = {},
): Promise<TestUser> {
	const plan = options.plan ?? "free";
	const timeout = options.timeoutMs ?? COLD_START_TIMEOUT_MS;

	// `?plan=` skips the plan step, and the team-name field only exists *on* that
	// step - a Team signup that skips it silently gets the default team name.
	const choosesTeamName = plan === "team";
	await page.goto(choosesTeamName ? "/signup" : `/signup?plan=${plan}`);
	const appOrigin = new URL(page.url()).origin;

	if (choosesTeamName) {
		await expect(
			page.getByRole("heading", { name: "Choose your plan" }),
		).toBeVisible({ timeout });
		// The plan tiles are unlabelled buttons and their names are hardcoded
		// English in `packages/shared/src/pricing.ts`, not message keys, so the
		// only tile whose text mentions Team is the one to click.
		await page.locator("button").filter({ hasText: TEAM_PLAN_NAME }).click();
		await page.locator("#organizationName").fill(user.organizationName);
		await page.getByRole("button", { name: "Continue" }).click();
	}

	await expect(
		page.getByRole("heading", { name: "Create your account" }),
	).toBeVisible({ timeout });

	await page.locator("#name").fill(user.name);
	await page.locator("#email").fill(user.email);
	await page.locator("#password").fill(user.password);

	const kit = await saveEmergencyKit(
		page,
		page.getByTestId("emergency-kit-download-button"),
	);
	await expect(
		page.getByText("Your Secret Key & Recovery Key have been saved"),
	).toBeVisible({ timeout });

	const since = mailOutboxNow();
	await page.getByRole("button", { name: "Continue to verification" }).click();

	await expect(
		page.getByRole("heading", { name: "Verify your email" }),
	).toBeVisible({ timeout });

	const code = await waitForCode({
		purpose: "signup",
		email: user.email,
		since,
	});

	// One real input backs the six decorative slots.
	await page.locator("#signup-verification-step-code").fill(code);
	await page.getByRole("button", { name: "Verify code" }).click();

	// A paid plan hands straight off to Stripe checkout. Depending on the test
	// Stripe configuration that may stay on local /billing or reach the hosted
	// checkout page. The account and Team exist either way; only the subscription
	// is missing until the database fixture activates it.
	await page.waitForURL(
		plan === "free"
			? "**/home"
			: (url) =>
					url.pathname === "/billing" || url.hostname === "checkout.stripe.com",
		{ timeout },
	);
	if (plan !== "free") {
		await page.goto(new URL("/home", appOrigin).href);
		await unlock(page, user);
		await page.waitForURL("**/home", { timeout });
	}
	await waitForAppReady(page);
	return { ...user, ...kit };
}

export interface SelfHostedSignUpOptions {
	/**
	 * The `/invite/$token` link this signup accepts. Without it the form is the
	 * bootstrap one at `/signup`, which only a server with no users at all
	 * still serves.
	 */
	inviteUrl?: string;
	/** Budget for the whole flow; WASM key generation and SRP dominate it. */
	timeoutMs?: number;
}

/**
 * Complete a signup against a self-hosted server, where `SelfHostedSignUpForm`
 * is what `/signup` and `/invite/$token` both render.
 *
 * A different form from the one `signUp()` drives. The server reports
 * `requiresEmailVerification: false` in self-hosted mode, so there is no code
 * to wait for and the outbox never receives one.
 */
export async function signUpSelfHosted(
	page: Page,
	user: TestUser = generateTestUser(),
	options: SelfHostedSignUpOptions = {},
): Promise<TestUser> {
	const timeout = options.timeoutMs ?? COLD_START_TIMEOUT_MS;
	const inviteUrl = options.inviteUrl;

	// Which form renders is decided by `registrationStatus`, which is undefined
	// on first paint - so the cloud plan step flashes before the swap. Anchoring
	// on the self-hosted heading is what waits that swap out.
	await gotoRoute(
		page,
		inviteUrl ?? "/signup",
		page.getByRole("heading", {
			name: uiText(
				inviteUrl
					? "auth_self_hosted_title_accept_invitation"
					: "auth_self_hosted_title_create_admin",
			),
		}),
	);

	const form = page.getByTestId("signup-form");
	await form.locator("#name").fill(user.name);
	if (inviteUrl) {
		// The invitation fixes the address, and the input is disabled.
		await expect(form.locator("#email")).toHaveValue(user.email);
	} else {
		await form.locator("#email").fill(user.email);
	}
	await form.locator("#password").fill(user.password);

	const emergencyKit = page.getByTestId("emergency-kit-download-button");
	const kit = await saveEmergencyKit(page, emergencyKit);
	await expect(emergencyKit).toContainText(
		uiText("auth_signup_emergency_kit_saved_title"),
	);

	// The submit button stays disabled until the kit has been taken.
	const submit = page.getByTestId("signup-submit-button");
	await expect(submit).toBeEnabled({ timeout });
	await submit.click();

	// An invitation is accepted server-side as part of the signup, which is what
	// lands the new account on the team rather than on its own home.
	await page.waitForURL(inviteUrl ? "**/team" : "**/home", { timeout });
	await waitForAppReady(page);
	return { ...user, ...kit };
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

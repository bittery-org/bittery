import type { Page } from "@playwright/test";
import {
	expect,
	generateTestUser,
	signIn,
	signOut,
	signUp,
	type TestUser,
	test,
	waitForAppReady,
} from "../fixtures/auth";
import { runE2eSql, sqlString } from "../fixtures/e2e-database";
import { uiText } from "../fixtures/messages";
import { reloadRoute, unlock } from "../fixtures/vault";

/**
 * Sign-in, quick unlock, sign-out and the states the login screen shows in
 * between.
 *
 * One signup for the whole file, on a throwaway context: PBKDF2 at 600k
 * iterations plus SRP and RSA key generation is far too expensive to repeat per
 * test, and nothing here needs a second account.
 */

/** Vite's first paint of an auth route on a cold dev server. */
const COLD_START_MS = 60000;

/** One SRP handshake, which re-derives the master key from the password. */
const SIGN_IN_MS = 120000;

const RUNTIME_STORAGE_PREFIX = "bittery:runtime:platform-storage:";
const TRANSITIONAL_CREDENTIAL_SUFFIXES = [
	"session_data",
	"jwt_token",
	"vault_keys",
	"encrypted_private_key",
	"secret_key",
	"pinned_kdf_params",
	"last_biometric_auth",
].map((name) => `_${name}`);

/**
 * Any `toast.error`, whatever its wording.
 *
 * `@bittery/ui` renders every toast through `toast.custom`, so Sonner stamps
 * `data-type="default"` on all of them and the destructive icon tint is the
 * only thing in the DOM that distinguishes an error from a success. `.first()`
 * because one failure can raise more than one toast.
 */
function errorToast(page: Page) {
	return page
		.locator("[data-sonner-toast]")
		.filter({ has: page.locator(".text-destructive") })
		.first();
}

/** The part of a Secret Key the server keeps, so it can be shown as a hint. */
function secretKeyHint(secretKey: string): string {
	return secretKey.split("-").slice(0, 2).join("-");
}

/** The exact transitional and Runtime names one signed-in browser stores. */
async function accountStorageShape(page: Page) {
	return page.evaluate(() => {
		const rawAccounts = localStorage.getItem("bittery_accounts_list");
		const accountsDocument = rawAccounts
			? (JSON.parse(rawAccounts) as {
					version?: number;
					accounts?: Array<{ accountId: string }>;
				})
			: null;
		return {
			activeAccountId: localStorage.getItem("bittery_active_account"),
			accounts: accountsDocument,
			webAccountId: localStorage.getItem("bittery_web_account_id"),
			runtimeAccountId: localStorage.getItem("bittery_runtime_account_id"),
			accountDeletionMarker: localStorage.getItem("bittery_account_deletion"),
			secretKeyNames: Object.keys(localStorage)
				.filter((key) => key.endsWith("_secret_key"))
				.sort(),
		};
	});
}

/** Account teardown evidence without rejecting legitimate Device-wide Runtime documents. */
async function removedAccountStorageShape(
	page: Page,
	runtimeAccountId: string,
) {
	return page.evaluate(
		({ forbiddenSuffixes, runtimeAccountId, runtimePrefix }) => {
			const runtimeAccountPrefix = `${runtimePrefix}account:${new TextEncoder().encode(runtimeAccountId).byteLength}:${runtimeAccountId}:`;
			const matchingKeys = (store: Storage, prefix: string) =>
				Object.keys(store)
					.filter((key) => key.startsWith(prefix))
					.sort();
			const transitionalCredentialKeys = (store: Storage) =>
				Object.keys(store)
					.filter((key) => key.startsWith("bittery_account_"))
					.filter((key) =>
						forbiddenSuffixes.some((suffix) => key.endsWith(suffix)),
					)
					.sort();
			return {
				localRuntimeAccountKeys: matchingKeys(
					localStorage,
					runtimeAccountPrefix,
				),
				sessionRuntimeAccountKeys: matchingKeys(
					sessionStorage,
					runtimeAccountPrefix,
				),
				localTransitionalCredentialKeys:
					transitionalCredentialKeys(localStorage),
				sessionTransitionalCredentialKeys:
					transitionalCredentialKeys(sessionStorage),
			};
		},
		{
			forbiddenSuffixes: TRANSITIONAL_CREDENTIAL_SUFFIXES,
			runtimeAccountId,
			runtimePrefix: RUNTIME_STORAGE_PREFIX,
		},
	);
}

/** Every value the app keeps in this browser profile, by the store that holds it. */
async function browserStorage(page: Page) {
	return page.evaluate(() => {
		const copy = (store: Storage): Record<string, string> =>
			Object.fromEntries(Object.entries(store));
		return { local: copy(localStorage), session: copy(sessionStorage) };
	});
}

let user: TestUser;
let signedUpStorage: Awaited<ReturnType<typeof browserStorage>>;

test.beforeAll(async ({ browser }) => {
	test.setTimeout(300000);
	const context = await browser.newContext();
	try {
		const page = await context.newPage();
		user = await signUp(page, generateTestUser());
		signedUpStorage = await browserStorage(page);
	} finally {
		await context.close();
	}
});

test("each stored value lives in the store that owns it, and no legacy credential remains", () => {
	const { local, session } = signedUpStorage;
	const accountId = local.bittery_active_account ?? "";
	expect(accountId).not.toBe("");
	const accountsDocument = JSON.parse(local.bittery_accounts_list ?? "") as {
		version: number;
		accounts: Array<{ accountId: string }>;
	};
	const webAccountId = local.bittery_web_account_id ?? null;
	const runtimeAccountId = local.bittery_runtime_account_id ?? "";

	// Signup may reuse the pre-login id as its transitional Account. Runtime
	// authentication owns a distinct Account id and does not mirror its Session.
	expect(webAccountId === null || webAccountId === accountId).toBe(true);
	expect(accountsDocument.version).toBe(2);
	expect(accountsDocument.accounts.map((account) => account.accountId)).toEqual(
		[accountId],
	);
	expect(runtimeAccountId).not.toBe("");
	expect(runtimeAccountId).not.toBe(accountId);
	// Deletion recovery state is absent in an ordinary signed-in profile.
	expect(local).not.toHaveProperty("bittery_account_deletion");
	expect(local).toHaveProperty("bittery_device_key");

	for (const store of [local, session]) {
		expect(
			Object.keys(store)
				.filter((key) => key.startsWith("bittery_account_"))
				.filter((key) =>
					TRANSITIONAL_CREDENTIAL_SUFFIXES.some((suffix) =>
						key.endsWith(suffix),
					),
				),
		).toEqual([]);
	}
	for (const name of ["biometric_enabled", "server_url", "travel_mode_cache"]) {
		expect(local).toHaveProperty(`bittery_account_${accountId}_${name}`);
	}

	const runtimeAccountPrefix = `${RUNTIME_STORAGE_PREFIX}account:${new TextEncoder().encode(runtimeAccountId).byteLength}:${runtimeAccountId}:incarnation:`;
	const runtimeKeys = (store: Record<string, string>) =>
		Object.keys(store).filter((key) => key.startsWith(RUNTIME_STORAGE_PREFIX));
	const runtimeLocalKeys = runtimeKeys(local);
	expect(runtimeLocalKeys).toContain(`${RUNTIME_STORAGE_PREFIX}device-catalog`);
	expect(runtimeLocalKeys).toContain(`${RUNTIME_STORAGE_PREFIX}device-key`);
	expect(runtimeLocalKeys).toHaveLength(4);
	expect(
		runtimeLocalKeys
			.filter((key) => key.startsWith(runtimeAccountPrefix))
			.map((key) => key.split(":").at(-1))
			.sort(),
	).toEqual(["metadata", "quick-unlock"]);
	const runtimeSessionKeys = runtimeKeys(session);
	expect(runtimeSessionKeys).toHaveLength(1);
	expect(runtimeSessionKeys[0]?.startsWith(runtimeAccountPrefix)).toBe(true);
	expect(runtimeSessionKeys[0]?.endsWith(":current-session")).toBe(true);
});

test("a fresh device signs in with email, Secret Key and password, and is offered the Secret Key hint", async ({
	page,
}) => {
	test.setTimeout(SIGN_IN_MS + COLD_START_MS);

	await page.goto("/login");
	const form = page.getByTestId("signin-form");
	// A context that has never held this account gets the full three-field form.
	await expect(form.locator("#secretKey")).toBeVisible({
		timeout: COLD_START_MS,
	});

	const hint = secretKeyHint(user.secretKey);
	await expect(page.getByText(hint)).toHaveCount(0);

	await form.locator("#email").fill(user.email);
	await form.locator("#email").blur();
	// The hint is looked up from the typed address, so it can only appear once
	// the server has recognised the account.
	await expect(page.getByText(hint)).toBeVisible();

	await form.locator("#secretKey").fill(user.secretKey);
	await form.locator("#password").fill(user.password);
	await page.getByTestId("signin-submit-button").click();

	await page.waitForURL("**/home", { timeout: SIGN_IN_MS });
	await waitForAppReady(page);
});

test("quick unlock takes the master password alone", async ({ page }) => {
	test.setTimeout(SIGN_IN_MS * 2 + COLD_START_MS);

	// Quick unlock is offered exactly when the device still holds the Secret Key and
	// pinned KDF profile, which is what the sign-in just above leaves behind.
	await signIn(page, user);

	await page.goto("/login");
	const form = page.getByTestId("signin-form");
	const email = form.locator("#email");
	await expect(email).toBeDisabled({ timeout: COLD_START_MS });
	await expect(email).toHaveValue(user.email);
	await expect(form.locator("#secretKey")).toHaveCount(0);

	await form.locator("#password").fill(user.password);
	await page.getByTestId("signin-submit-button").click();

	await page.waitForURL("**/home", { timeout: SIGN_IN_MS });
	await waitForAppReady(page);
});

test("a wrong master password is refused and keeps the user on /login", async ({
	page,
}) => {
	test.setTimeout(SIGN_IN_MS + COLD_START_MS);

	await page.goto("/login");
	const form = page.getByTestId("signin-form");
	await expect(form.locator("#secretKey")).toBeVisible({
		timeout: COLD_START_MS,
	});

	await form.locator("#email").fill(user.email);
	await form.locator("#secretKey").fill(user.secretKey);
	await form.locator("#password").fill(`${user.password}-wrong`);
	await page.getByTestId("signin-submit-button").click();

	await expect(errorToast(page)).toContainText(
		uiText("auth_signin_error_sign_in"),
		{ timeout: SIGN_IN_MS },
	);
	await expect(form.locator("#password")).toBeFocused();
	await expect(page).toHaveURL(/\/login/);
	await expect(form.locator("#secretKey")).toBeVisible();
	// Nothing was unlocked: no named Account material reached this device.
	const failedShape = await accountStorageShape(page);
	expect(failedShape.secretKeyNames).toEqual([]);
	expect(failedShape.accounts).toBeNull();
	expect(failedShape.activeAccountId).toBe(failedShape.webAccountId);
	expect(failedShape.runtimeAccountId).toBeNull();
	expect(failedShape.accountDeletionMarker).toBeNull();
});

test("signing out removes the account from the device and forces a full sign-in", async ({
	page,
}) => {
	test.setTimeout(SIGN_IN_MS + COLD_START_MS);

	await signIn(page, user);
	const signedInShape = await accountStorageShape(page);
	expect(signedInShape.activeAccountId).not.toBeNull();
	expect(signedInShape.webAccountId).not.toBeNull();
	// A fresh browser may keep using its pre-login transitional id. Runtime
	// Sign-in owns a different Account and mirrors no credentials into that store.
	expect(signedInShape.activeAccountId).toBe(signedInShape.webAccountId);
	expect(signedInShape.accounts).toBeNull();
	expect(signedInShape.secretKeyNames).toEqual([]);
	expect(signedInShape.runtimeAccountId).not.toBeNull();
	expect(signedInShape.runtimeAccountId).not.toBe(
		signedInShape.activeAccountId,
	);
	expect(signedInShape.runtimeAccountId).not.toBe(signedInShape.webAccountId);
	expect(signedInShape.accountDeletionMarker).toBeNull();
	const removedRuntimeAccountId = signedInShape.runtimeAccountId;
	if (!removedRuntimeAccountId) {
		throw new Error("Sign-in did not persist the Runtime Account id.");
	}

	await signOut(page);

	const form = page.getByTestId("signin-form");
	await expect(form.locator("#secretKey")).toBeVisible({
		timeout: COLD_START_MS,
	});
	await expect(form.locator("#email")).toBeEnabled();
	await expect(form.locator("#email")).toHaveValue("");
	// Sign-out on web removes the account outright, so no Secret Key is left for
	// the next person at this browser profile.
	const signedOutShape = await accountStorageShape(page);
	expect(signedOutShape).toEqual({
		activeAccountId: null,
		accounts: { version: 2, accounts: [] },
		webAccountId: null,
		runtimeAccountId: null,
		accountDeletionMarker: null,
		secretKeyNames: [],
	});
	expect(
		await removedAccountStorageShape(page, removedRuntimeAccountId),
	).toEqual({
		localRuntimeAccountKeys: [],
		sessionRuntimeAccountKeys: [],
		localTransitionalCredentialKeys: [],
		sessionTransitionalCredentialKeys: [],
	});
});

test("an expired session keeps password-only Quick Unlock available", async ({
	page,
}) => {
	test.setTimeout(SIGN_IN_MS + COLD_START_MS);

	await signIn(page, user);
	// The Server decides when a Session ends, and a Session lives longer than a test.
	runE2eSql(
		`UPDATE session SET expires_at = now() - interval '1 day' WHERE user_id = (SELECT id FROM "user" WHERE email = '${sqlString(user.email)}')`,
	);

	await page.goto("/login");
	const form = page.getByTestId("signin-form");
	await expect(form.locator("#email")).toBeDisabled({ timeout: COLD_START_MS });
	await expect(form.locator("#email")).toHaveValue(user.email);
	await expect(form.locator("#secretKey")).toHaveCount(0);

	await form.locator("#password").fill(user.password);
	await page.getByTestId("signin-submit-button").click();
	await page.waitForURL("**/home", { timeout: SIGN_IN_MS });
	await waitForAppReady(page);
});

test("a new document asks for the master password and leads back to its page with the search parameters", async ({
	page,
}) => {
	test.setTimeout(SIGN_IN_MS * 3 + COLD_START_MS);
	await signIn(page, user);

	// The address Stripe sends a person back to.
	const heading = page.getByRole("heading", {
		name: uiText("billing_page_heading"),
	});
	await reloadRoute(page, "/billing?checkout=cancel", user.password, heading);
	await page.reload();
	await unlock(page, user.password);
	await expect(heading).toBeVisible({ timeout: SIGN_IN_MS });
	expect(new URL(page.url()).search).toBe("?checkout=cancel");

	// Anybody can write a link to the login page. It never leads out of the app.
	await page.goto("/login?redirect=%2F%2Fevil.example%2Fvaults");
	await unlock(page, user.password);
	await page.waitForURL("**/home", { timeout: SIGN_IN_MS });
	await waitForAppReady(page);
});

test("a deep link on a new device lands on its page after the sign-in", async ({
	page,
}) => {
	test.setTimeout(SIGN_IN_MS + COLD_START_MS);

	await page.goto("/vaults");
	await page.waitForURL(/\/login/, { timeout: COLD_START_MS });
	const form = page.getByTestId("signin-form");
	await expect(form.locator("#secretKey")).toBeVisible({
		timeout: COLD_START_MS,
	});
	await form.locator("#email").fill(user.email);
	await form.locator("#secretKey").fill(user.secretKey);
	await form.locator("#password").fill(user.password);
	await page.getByTestId("signin-submit-button").click();

	await page.waitForURL(/\/vaults/, { timeout: SIGN_IN_MS });
	await waitForAppReady(page);
});

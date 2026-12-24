import type { Page } from "@playwright/test";
import { expect, generateTestUser, signUp, test } from "../fixtures/auth";
import { uiText } from "../fixtures/messages";
import {
	appShell,
	openSettings,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

// Authentication in this file necessarily handles real passwords and Secret Keys. Keep
// Playwright from persisting browser state or API-call arguments in retry artifacts.
test.use({ trace: "off", screenshot: "off", video: "off" });

const RUNTIME_STORAGE_PREFIX = "bittery:runtime:platform-storage:";

async function signUpWithoutCredentialArtifacts(
	page: Page,
	user: ReturnType<typeof generateTestUser>,
) {
	try {
		return await signUp(page, user);
	} catch (error) {
		// Playwright 1.62 still writes an ARIA error-context attachment when all
		// configured media artifacts are off. Never leave a credential ceremony in
		// that snapshot when setup itself fails.
		await page.goto("about:blank").catch(() => undefined);
		throw error;
	}
}

async function openLogOutDialog(page: Page): Promise<void> {
	await page.getByTestId("user-menu").click();
	await page.getByTestId("sign-out-button").click();
	await expect(page.getByTestId("log-out-dialog")).toBeVisible();
}

async function openDeleteDialog(
	page: Page,
	user: { email: string; password: string },
): Promise<void> {
	await openSettings(page);
	await page.getByTestId("settings-tab-general").click();
	await page
		.getByRole("button", {
			name: uiText("settings_delete_account_dialog_trigger"),
		})
		.click();
	const dialog = page.getByTestId("delete-account-dialog");
	await dialog.locator("#confirmEmail").fill(user.email);
	await dialog.locator("#deletePassword").fill(user.password);
	await dialog
		.locator("#confirmText")
		.fill(uiText("settings_delete_account_dialog_confirm_phrase"));
}

const runtimeAccountId = (page: Page) =>
	page.evaluate(() => localStorage.getItem("bittery_runtime_account_id"));

/** The browser refuses to delete what Core stored, until `allowRemoval`. */
async function refuseRemoval(page: Page): Promise<void> {
	await page.evaluate((prefix) => {
		const original = Storage.prototype.removeItem;
		Storage.prototype.removeItem = function (key: string) {
			if (key.startsWith(prefix)) throw new Error("The browser refuses");
			return original.call(this, key);
		};
		Object.assign(globalThis, {
			allowRemoval: () => {
				Storage.prototype.removeItem = original;
			},
		});
	}, RUNTIME_STORAGE_PREFIX);
}

const allowRemoval = (page: Page) =>
	page.evaluate(() =>
		(globalThis as unknown as { allowRemoval(): void }).allowRemoval(),
	);

test("Log out asks first, and then nothing of the Account is left", async ({
	page,
}) => {
	test.setTimeout(300000);
	await signUpWithoutCredentialArtifacts(page, generateTestUser());
	const accountId = await runtimeAccountId(page);
	expect(accountId).not.toBeNull();
	const cached = () =>
		page.evaluate(async () => {
			// @ts-expect-error Vite serves this browser-only module path to the E2E page.
			const { queryClient } = await import("/src/router.tsx");
			return queryClient.getQueryData(["e2e", "teardown-cache"]) ?? null;
		});
	await page.evaluate(async () => {
		// @ts-expect-error Vite serves this browser-only module path to the E2E page.
		const { queryClient } = await import("/src/router.tsx");
		queryClient.setQueryData(["e2e", "teardown-cache"], "sensitive");
	});

	await openLogOutDialog(page);
	await page.getByTestId("log-out-cancel").click();
	await expect(page.getByTestId("log-out-dialog")).toBeHidden();
	expect(await runtimeAccountId(page)).toBe(accountId);
	expect(await cached()).toBe("sensitive");

	await openLogOutDialog(page);
	await page.getByTestId("log-out-confirm").click();
	await page.waitForURL("**/login", { timeout: VAULT_READY_TIMEOUT_MS });
	expect(await cached()).toBeNull();
	expect(
		await page.evaluate(
			(accountId) =>
				[localStorage, sessionStorage]
					.flatMap((store) => Object.entries(store))
					.filter((entry) => entry.join().includes(accountId)),
			accountId as string,
		),
	).toEqual([]);
});

test("Log out names what is left and stays until a further attempt removes it", async ({
	page,
}) => {
	test.setTimeout(300000);
	await signUpWithoutCredentialArtifacts(page, generateTestUser());
	const accountId = await runtimeAccountId(page);
	const path = new URL(page.url()).pathname;
	await refuseRemoval(page);
	const left = page
		.getByTestId("log-out-incomplete-areas")
		.getByRole("listitem");

	await openLogOutDialog(page);
	await page.getByTestId("log-out-confirm").click();
	await expect(left).toHaveText([uiText("teardown_area_platform_storage")]);
	expect(new URL(page.url()).pathname).toBe(path);
	expect(await runtimeAccountId(page)).toBe(accountId);

	// A closed dialog forgets nothing.
	await page.getByTestId("log-out-cancel").click();
	await openLogOutDialog(page);
	await expect(left).toHaveCount(1);
	await allowRemoval(page);
	await page.getByTestId("log-out-confirm").click();
	await page.waitForURL("**/login", { timeout: VAULT_READY_TIMEOUT_MS });
	expect(await runtimeAccountId(page)).toBeNull();
});

test("Use a different account says when it failed, and then asks for everything", async ({
	page,
}) => {
	test.setTimeout(300000);
	await signUpWithoutCredentialArtifacts(page, generateTestUser());
	await page.goto("/login");
	const form = page.getByTestId("signin-form");
	const different = page.getByTestId("use-different-account");
	await expect(different).toBeVisible();
	// It asks first, because this browser then forgets the Secret Key.
	const question = page.getByTestId("leave-account-question");
	const leave = question.getByRole("button", {
		name: uiText("unlock_leave_action"),
	});
	await different.click();
	await question.getByRole("button", { name: uiText("cancel") }).click();
	await expect(question).toBeHidden();
	await page.evaluate(async () => {
		// @ts-expect-error Vite serves this browser-only module path to the E2E page.
		const { runtimeClient } = await import("/src/lib/runtime.ts");
		const { signOut } = runtimeClient;
		runtimeClient.signOut = async () => {
			runtimeClient.signOut = signOut;
			throw new Error("refused once");
		};
	});

	await different.click();
	await leave.click();
	await expect(
		page.locator("[data-sonner-toast]").filter({
			hasText: uiText("unlock_leave_failed"),
		}),
	).toBeVisible();
	await expect(page.getByTestId("unlock-form")).toBeAttached();

	await leave.click();
	await expect(form).toBeVisible();
	await expect(form.locator("#email")).toHaveValue("");
	await expect(different).toHaveCount(0);
});

test("Danger Zone deletion stays with its Account until all of it is gone, and then the other one is open", async ({
	page,
	browser,
}) => {
	test.setTimeout(300000);
	const fallbackContext = await browser.newContext();
	const fallback = await signUpWithoutCredentialArtifacts(
		await fallbackContext.newPage(),
		generateTestUser(),
	);
	await fallbackContext.close();
	const disposable = await signUpWithoutCredentialArtifacts(
		page,
		generateTestUser(),
	);
	const accountId = (await runtimeAccountId(page)) as string;
	await page.evaluate(
		async ({ activeRuntimeAccountId, activePassword, fallback }) => {
			const runtimeModuleUrl = "/src/lib/runtime.ts";
			const authServerModuleUrl = "/src/lib/auth-server.ts";
			const [{ runtimeClient }, { getServerUrl }] = await Promise.all([
				import(/* @vite-ignore */ runtimeModuleUrl),
				import(/* @vite-ignore */ authServerModuleUrl),
			]);
			await runtimeClient.lock(activeRuntimeAccountId);
			await runtimeClient.signIn({
				serverUrl: getServerUrl(),
				email: fallback.email,
				masterPassword: fallback.password,
				secretKey: fallback.secretKey,
				insecureTransportConfirmed: false,
			});
			const originalRemoveAccount =
				runtimeClient.removeAccount.bind(runtimeClient);
			runtimeClient.removeAccount = async (
				accountId: string,
				options?: { signal?: AbortSignal },
			) => {
				const removed = JSON.parse(
					localStorage.getItem("__e2e_removed_runtime_accounts") ?? "[]",
				) as string[];
				removed.push(accountId);
				localStorage.setItem(
					"__e2e_removed_runtime_accounts",
					JSON.stringify(removed),
				);
				return originalRemoveAccount(accountId, options);
			};
			await runtimeClient.quickUnlock({
				accountId: activeRuntimeAccountId,
				masterPassword: activePassword,
			});
			runtimeClient.selectAccount(activeRuntimeAccountId);
		},
		{
			activeRuntimeAccountId: accountId,
			activePassword: disposable.password,
			fallback,
		},
	);
	// The lock led to the lock screen, and a new document would lock again.
	await page.evaluate(() => window.history.pushState(null, "", "/vaults"));
	await expect(appShell(page)).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect.poll(() => runtimeAccountId(page)).toBe(accountId);
	let deleteRequests = 0;
	await page.route("**/api/v1/users/me", async (route) => {
		if (route.request().method() === "DELETE") deleteRequests += 1;
		await route.continue();
	});
	await refuseRemoval(page);
	await openDeleteDialog(page, disposable);
	const dialog = page.getByTestId("delete-account-dialog");
	const target = dialog.locator("[data-account-id]");
	await expect(target).toHaveAttribute("data-account-id", accountId);
	await expect(target).toHaveAttribute("data-account-email", disposable.email);

	await dialog.getByTestId("delete-account-confirm").click();
	await expect(
		dialog.getByTestId("delete-account-incomplete-areas"),
	).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	expect(deleteRequests).toBe(1);
	await expect
		.poll(() =>
			page.evaluate(async () => {
				// @ts-expect-error Vite serves this browser-only module path to the page.
				const { runtimeClient } = await import("/src/lib/runtime.ts");
				return runtimeClient.resolveAccount();
			}),
		)
		// An Account stays listed until all of it is gone, so the other one does not step in yet.
		.toBe(accountId);
	await expect(target).toHaveAttribute("data-account-id", accountId);
	await expect(target).toHaveAttribute("data-account-email", disposable.email);
	await expect(dialog).not.toContainText(fallback.email);
	await dialog.getByTestId("delete-account-cancel").click();
	await expect(dialog).toBeHidden();
	await page
		.getByRole("button", {
			name: uiText("settings_delete_account_dialog_trigger"),
		})
		.click();
	await expect(
		dialog.getByTestId("delete-account-incomplete-areas"),
	).toBeVisible();
	await expect(target).toHaveAttribute("data-account-id", accountId);
	await expect(target).toHaveAttribute("data-account-email", disposable.email);
	await expect(dialog).not.toContainText(fallback.email);
	await allowRemoval(page);
	await dialog.getByTestId("delete-account-confirm").click();
	// The other Account of this browser is still open, so `/` leads there.
	await page.waitForURL("**/vaults", { timeout: VAULT_READY_TIMEOUT_MS });
	await page.getByTestId("user-menu").click();
	await expect(page.getByRole("menu")).toContainText(fallback.email);
	await page.keyboard.press("Escape");
	expect(deleteRequests).toBe(1);
	expect(
		await page.evaluate(() =>
			JSON.parse(
				localStorage.getItem("__e2e_removed_runtime_accounts") ?? "[]",
			),
		),
		// The first attempt belongs to the deletion itself.
	).toEqual([accountId]);
});

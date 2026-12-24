import {
	expect,
	generateTestLoginItem,
	signIn,
	signOut,
	signUp,
	test,
} from "../fixtures/auth";
import {
	createItem,
	createVault,
	expectAllSent,
	itemRow,
	openAllItems,
	unlock,
} from "../fixtures/vault";

/**
 * Proves the harness end to end: a fresh database, the dev mail outbox, real
 * WASM key generation, SRP sign-in and item decryption after a full sign-out.
 * If this fails, no other spec is trustworthy.
 */
test("signup, vault, item, sign out, full sign-in", async ({
	page,
	testUser,
}) => {
	// Sign-in and restart unlock handshakes plus WASM key generation live in this test.
	test.setTimeout(240000);

	const user = await signUp(page, testUser);
	expect(user.secretKey).toMatch(/^A3-/);

	// A document navigation replaces the Worker owner. Retained Accounts must stay locked
	// until a real password Quick Unlock restores the Runtime's live keys.
	async function restartIntoVaults() {
		await page.goto("/vaults");
		await expect(page.getByTestId("unlock-form")).toBeVisible({
			timeout: 30000,
		});
		await expect(page.locator("#secretKey")).toHaveCount(0);
		await unlock(page, user.password);
		await openAllItems(page);
	}
	await restartIntoVaults();

	await createVault(page, `Smoke Vault ${Date.now()}`);
	const item = generateTestLoginItem();
	await createItem(page, "login", async (form) => {
		await form.locator("#title").fill(item.title);
		await form.locator("#username").fill(item.username);
		await form.locator("#password").fill(item.password);
		await form.locator("#url").fill(item.url);
	});

	const row = itemRow(page, item.title);
	await expect(row).toBeVisible({ timeout: 30000 });
	// Signing out clears this device, also of what still waits to be sent.
	await expectAllSent(page);

	await signOut(page);
	await signIn(page, user);

	await restartIntoVaults();
	await expect(row).toBeVisible({ timeout: 30000 });
});

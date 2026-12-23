import { expect, generateTestUser, signUp, test } from "../fixtures/auth";
import { runE2eSql, sqlString } from "../fixtures/e2e-database";
import {
	createItem,
	createVault,
	itemRow,
	renameItem,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

test("an Item is created and edited twice offline, and each change arrives once although every first answer is lost", async ({
	page,
	context,
}) => {
	test.setTimeout(180000);
	await signUp(page, generateTestUser());
	await createVault(page, "Offline");
	const heard = new Set<string>();
	const sent: string[] = [];
	await context.route("**/api/v1/vaults/*/items/**", async (route) => {
		const operationId = route.request().headers()["idempotency-key"];
		if (!operationId) return route.continue();
		sent.push(operationId);
		if (heard.has(operationId)) return route.continue();
		heard.add(operationId);
		await route.fetch();
		await route.abort("connectionreset");
	});

	await context.setOffline(true);
	const itemId = await createItem(page, "login", (sheet) =>
		sheet.locator("#title").fill("First"),
	);
	await renameItem(page, "First", "Second");
	await renameItem(page, "Second", "Third");
	await context.setOffline(false);

	await expect(page.getByTestId("item-status-pending")).toHaveCount(0, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(itemRow(page, "Third")).toBeVisible();
	await expect(page.getByTestId("item-row")).toHaveCount(1);
	await expect(page.getByTestId("unsaved-changes-notice")).toHaveText("");
	expect(heard.size).toBe(3);
	expect(sent).toHaveLength(6);
	const version = runE2eSql(
		`SELECT 'version ' || version FROM item WHERE id = '${sqlString(itemId)}';`,
	);
	expect(version).toContain("version 3");
});

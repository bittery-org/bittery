import { expect, generateTestUser, signUp, test } from "../fixtures/auth";
import { runE2eSql, sqlString } from "../fixtures/e2e-database";
import {
	createItem,
	createVault,
	expectAllSent,
	itemRow,
	renameItem,
} from "../fixtures/vault";

test("an Item is created and edited twice offline, and each change arrives once although every first answer is lost", async ({
	page,
	context,
}) => {
	test.setTimeout(180000);
	await signUp(page, generateTestUser());
	await createVault(page, "Offline");
	/** How often each change was sent again. */
	const repeats = new Map<string, number>();
	const lostAnswers: unknown[] = [];
	let isOffline = true;
	await context.route("**/api/v1/**", async (route) => {
		// The network of the page says nothing about what this test sends itself.
		if (isOffline) return route.abort("internetdisconnected");
		const operationId = route.request().headers()["idempotency-key"];
		if (!operationId) return route.continue();
		const known = repeats.get(operationId);
		if (known !== undefined) {
			repeats.set(operationId, known + 1);
			return route.continue();
		}
		repeats.set(operationId, 0);
		const answer = await route.fetch();
		lostAnswers.push((await answer.json()).result?.status);
		await route.abort("connectionreset");
	});

	await context.setOffline(true);
	const itemId = await createItem(page, "login", (sheet) =>
		sheet.locator("#title").fill("First"),
	);
	await renameItem(page, "First", "Second");
	await renameItem(page, "Second", "Third");
	// The Server raises the version with every change that it applies.
	const stored = () =>
		runE2eSql(
			`SELECT 'items=' || count(*) || ' version=' || coalesce(max(version), 0) || ';' FROM item WHERE id = '${sqlString(itemId)}'`,
		);
	expect(stored()).toContain("items=0 ");
	isOffline = false;
	await context.setOffline(false);

	await expectAllSent(page);
	await expect(itemRow(page, "Third")).toBeVisible();
	await expect(page.getByTestId("item-row")).toHaveCount(1);
	await expect(page.getByTestId("unsaved-changes-notice")).toHaveText("");
	expect(lostAnswers).toEqual(["applied", "applied", "applied"]);
	expect(repeats.size).toBe(3);
	for (const count of repeats.values()) expect(count).toBeGreaterThan(0);
	expect(stored()).toContain("items=1 version=3;");
});

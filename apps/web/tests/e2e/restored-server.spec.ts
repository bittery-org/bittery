import type { Page } from "@playwright/test";
import { expect, generateTestUser, signUp, test } from "../fixtures/auth";
import { runE2eSql, sqlString } from "../fixtures/e2e-database";
import { uiText } from "../fixtures/messages";
import {
	closeItem,
	createItem,
	createVault,
	expectAllSent,
	itemRow,
	renameItem,
	toastWithText,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

/** So many at once that nobody would decide about each of them. */
const IMPORTED = 40;

const importMany = (page: Page, vaultId: string) =>
	page.evaluate(
		async ({ module, vaultId, count }) => {
			const { runtimeClient } = await import(module);
			await runtimeClient.importItems({
				accountId: runtimeClient.resolveAccount(),
				vaultId,
				items: Array.from({ length: count }, (_, index) => ({
					draft: {
						category: "login",
						data: { title: `Imported ${index + 1}` },
					},
					favorite: false,
				})),
			});
		},
		{ module: "/src/lib/runtime.ts", vaultId, count: IMPORTED },
	);

/** Only this one Vault and its owner go back in time, because other tests use the same Server. */
function backup(vaultId: string) {
	const table = `backup_${vaultId.replace(/\W/g, "_")}`;
	const vault = `'${sqlString(vaultId)}'`;
	const inVault = `vault_id = ${vault}`;
	const owner = `(SELECT user_id FROM vault_key WHERE ${inVault} AND role = 'owner')`;
	runE2eSql(`CREATE TABLE ${table} AS SELECT * FROM item WHERE ${inVault}`);
	runE2eSql(
		`CREATE TABLE ${table}_log AS SELECT max(seq) AS seq FROM sync_event`,
	);
	return {
		restore() {
			runE2eSql(
				`DELETE FROM item WHERE ${inVault}; INSERT INTO item SELECT * FROM ${table}; DELETE FROM sync_event WHERE seq > (SELECT seq FROM ${table}_log) AND user_id = ${owner}`,
			);
		},
		remove: () => runE2eSql(`DROP TABLE ${table}, ${table}_log`),
	};
}

test("what a restored server has lost comes back with one click", async ({
	page,
}) => {
	test.setTimeout(180000);
	await signUp(page, generateTestUser());
	const vaultId = await createVault(page, "Household");
	const add = (title: string) =>
		createItem(page, "login", (sheet) => sheet.locator("#title").fill(title));
	await add("Bank");
	await closeItem(page);
	await expectAllSent(page);
	const yesterday = backup(vaultId);
	try {
		await renameItem(page, "Bank", "Bank of today");
		await closeItem(page);
		await add("Made today");
		await closeItem(page);
		await importMany(page, vaultId);
		await expect(itemRow(page, "Imported 1")).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await expectAllSent(page);

		yesterday.restore();
		// Somebody comes back to the window, and Bittery looks at once.
		await page.evaluate(() =>
			document.dispatchEvent(new Event("visibilitychange")),
		);

		const notice = page.getByTestId("unsaved-changes-notice");
		const lost = IMPORTED + 2;
		await expect(notice).toContainText(
			uiText("newer_title_plural", { count: lost }),
			{ timeout: VAULT_READY_TIMEOUT_MS },
		);
		await expect(notice).toContainText(uiText("newer_text"));
		await expect(itemRow(page, "Bank")).toBeVisible();

		await notice
			.getByRole("button", { name: uiText("newer_save_all") })
			.click();

		await expect(
			toastWithText(page, uiText("newer_toast_saved_plural", { count: lost })),
		).toBeVisible();
		await expect(notice).toBeEmpty({ timeout: VAULT_READY_TIMEOUT_MS });
		await expectAllSent(page);
		for (const title of ["Bank of today", "Imported 1"])
			await expect(itemRow(page, title)).toBeVisible();
		await expect(itemRow(page, "Bank")).toHaveCount(0);
		const count = `SELECT 'items:' || count(*) || ';' FROM item WHERE vault_id = '${sqlString(vaultId)}'`;
		await expect.poll(() => runE2eSql(count)).toContain(`items:${lost};`);
	} finally {
		yesterday.remove();
	}
});

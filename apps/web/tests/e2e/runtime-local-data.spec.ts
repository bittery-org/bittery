import type { BrowserContext, Page } from "@playwright/test";
import {
	expect,
	generateTestLoginItem,
	generateTestUser,
	signUp,
	test,
} from "../fixtures/auth";
import { uiText } from "../fixtures/messages";
import {
	createItem,
	itemRow,
	openVault,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

test.setTimeout(300_000);

const button = (name: string) => ({ name, exact: true });

/** The origin without the app, so stored data can change after its owner has gone. */
async function outsideTheApp(context: BrowserContext): Promise<Page> {
	const page = await context.newPage();
	await page.route("**/local-data-fixture", (route) =>
		route.fulfill({
			contentType: "text/html",
			body: "<!doctype html><title>Local data fixture</title>",
		}),
	);
	await page.goto("/local-data-fixture");
	return page;
}

/** Signs up, creates one synced Item and leaves the app. */
async function deviceWithOneItem(context: BrowserContext) {
	const page = await context.newPage();
	const user = await signUp(page, generateTestUser());
	// Loading a page again would lock the Account.
	await page.locator('a[href="/vaults"]').first().click();
	const personal = page.getByTestId("vault-nav-link").first();
	await expect(personal).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	const vaultId = (await personal.getAttribute("data-vault-id")) ?? "";
	await openVault(page, vaultId);
	const item = generateTestLoginItem();
	await createItem(page, "login", async (sheet) => {
		await sheet.locator("#title").fill(item.title);
		await sheet.locator("#username").fill(item.username);
		await sheet.locator("#password").fill(item.password);
	});
	await expect
		.poll(() => waitingCount(page), {
			timeout: VAULT_READY_TIMEOUT_MS,
		})
		.toBe(0);
	return { page, user, vaultId, title: item.title };
}

async function waitingCount(page: Page): Promise<number> {
	return page.evaluate(async () => {
		const open = indexedDB.open("bittery_replica");
		const database = await new Promise<IDBDatabase>((resolve, reject) => {
			open.onsuccess = () => resolve(open.result);
			open.onerror = () => reject(open.error);
		});
		const rows = database.transaction("rows").objectStore("rows").getAll();
		return new Promise<number>((resolve, reject) => {
			rows.onsuccess = () =>
				resolve(rows.result.filter((row) => row.kind === "operation").length);
			rows.onerror = () => reject(rows.error);
		}).finally(() => database.close());
	});
}

async function unlock(page: Page, password: string): Promise<void> {
	const submit = page.getByRole(
		"button",
		button(uiText("auth_signin_button_unlock_vault")),
	);
	await expect(submit).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await page.locator("#password").fill(password);
	await submit.click();
	await page.waitForURL("**/vaults", { timeout: VAULT_READY_TIMEOUT_MS });
}

test("a reset replaces unreadable local data, and the password alone brings everything back", async ({
	browser,
}) => {
	const context = await browser.newContext();
	try {
		const device = await deviceWithOneItem(context);
		await device.page.close();
		const outside = await outsideTheApp(context);
		await outside.evaluate(async () => {
			const settled = (request: IDBOpenDBRequest) =>
				new Promise<void>((resolve, reject) => {
					request.onsuccess = () => resolve();
					request.onerror = () => reject(request.error);
				});
			await settled(indexedDB.deleteDatabase("bittery_replica"));
			const foreign = indexedDB.open("bittery_replica", 999);
			await settled(foreign);
			foreign.result.close();
		});

		const page = await context.newPage();
		await page.goto("/login");
		await expect(
			page.getByRole(
				"heading",
				button(uiText("runtime_storage_unavailable_title")),
			),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		const action = button(uiText("local_data_reset_action"));
		await page.getByRole("button", action).click();
		const dialog = page.getByTestId("reset-local-data-dialog");
		await expect(dialog.getByRole("listitem")).toHaveText([
			new RegExp(`${device.user.email}.*cannot be counted`),
		]);

		// Another tab with the app keeps its databases. The reset waits for it.
		await outside.evaluate(() => {
			void navigator.locks.request(
				"bittery:runtime-storage",
				{ mode: "shared" },
				() => new Promise(() => {}),
			);
		});
		await dialog.getByRole("button", action).click();
		await expect(dialog.getByRole("alert")).toHaveText(
			uiText("local_data_reset_failed"),
		);
		await outside.close();
		await dialog.getByRole("button", action).click();

		await unlock(page, device.user.password);
		await openVault(page, device.vaultId);
		await expect(itemRow(page, device.title)).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
	} finally {
		await context.close();
	}
});

test("an unreadable unsent change is reported once and does not stop the Account", async ({
	browser,
}) => {
	const context = await browser.newContext();
	try {
		const device = await deviceWithOneItem(context);
		await device.page.close();
		const outside = await outsideTheApp(context);
		await outside.evaluate(async () => {
			const open = indexedDB.open("bittery_replica");
			const database = await new Promise<IDBDatabase>((resolve, reject) => {
				open.onsuccess = () => resolve(open.result);
				open.onerror = () => reject(open.error);
			});
			const transaction = database.transaction(["heads", "rows"], "readwrite");
			const heads = transaction.objectStore("heads").getAllKeys();
			heads.onsuccess = () =>
				transaction.objectStore("rows").put({
					accountId: heads.result[0],
					kind: "operation",
					id: "unreadable-operation",
					payload: "{",
				});
			await new Promise<void>((resolve, reject) => {
				transaction.oncomplete = () => resolve();
				transaction.onerror = () => reject(transaction.error);
			});
			database.close();
		});

		const page = await context.newPage();
		await page.goto("/login");
		const notice = page.getByTestId("lost-changes-dialog");
		await expect(notice.getByRole("listitem")).toHaveText(
			[new RegExp(`${device.user.email}.*1 change`)],
			{ timeout: VAULT_READY_TIMEOUT_MS },
		);
		await notice
			.getByRole("button", button(uiText("local_data_lost_acknowledge")))
			.click();
		await expect(notice).toBeHidden();
		await unlock(page, device.user.password);
		await openVault(page, device.vaultId);
		await expect(itemRow(page, device.title)).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await page.reload();
		await expect(
			page.getByRole(
				"button",
				button(uiText("auth_signin_button_unlock_vault")),
			),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
		await expect(notice).toBeHidden();
	} finally {
		await context.close();
	}
});

import type { Page } from "@playwright/test";
import { nanoid } from "nanoid";
import { expect, generateTestUser, signUp, test } from "../fixtures/auth";
import { uiText } from "../fixtures/messages";
import {
	createItem,
	createVault,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

/** One signup (keygen included) plus a Vault and two Items. */
const TEST_BUDGET_MS = 300_000;

/** The Server resources the Dashboard used to read with a legacy credential. */
const DASHBOARD_PATHS = ["/api/v1/vaults", "/api/v1/vault-stats"];

/**
 * Every response from a Dashboard resource, from the page or its Runtime Worker. After a
 * Runtime Sign-in there is no legacy token, so any read of these would answer 401.
 */
function recordDashboardResponses(page: Page): string[] {
	const seen: string[] = [];
	page.context().on("response", (response) => {
		const { pathname } = new URL(response.url());
		if (
			DASHBOARD_PATHS.includes(pathname) ||
			pathname.startsWith("/api/v1/sessions")
		)
			seen.push(
				`${response.status()} ${response.request().method()} ${pathname}`,
			);
	});
	return seen;
}

function stat(page: Page, id: "vaults" | "items" | "teams" | "devices") {
	return page.getByTestId(`stat-${id}-value`);
}

async function openDashboard(page: Page): Promise<void> {
	// Client-side navigation: offline, a reload could not fetch the app shell.
	await page.locator('a[href="/home"]').first().click();
	await page.waitForURL("**/home");
}

test("the Dashboard counts Vaults and Items from the local Replica, online and offline", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signUp(page, generateTestUser());
	const responses = recordDashboardResponses(page);

	const vaultId = await createVault(page, `Dashboard ${nanoid(6)}`);
	for (const title of [`First ${nanoid(6)}`, `Second ${nanoid(6)}`]) {
		await createItem(page, "login", async (sheet) => {
			await sheet.locator("#title").fill(title);
			await sheet.locator("#password").fill(`pw-${nanoid(12)}`);
		});
	}
	// The sidebar lists every Vault the Replica holds, the signup's own included.
	const vaultCount = await page.getByTestId("vault-nav-link").count();
	expect(vaultCount).toBeGreaterThanOrEqual(1);

	const newVault = page.locator(
		`[data-testid="dashboard-vault"][data-vault-id="${vaultId}"]`,
	);
	const expectCounts = async () => {
		await expect(stat(page, "vaults")).toHaveText(String(vaultCount), {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await expect(stat(page, "items")).toHaveText("2");
		await expect(newVault).toContainText(
			uiText("dashboard_home_items_count_plural", { count: 2 }),
		);
	};

	await openDashboard(page);
	await expectCounts();

	await page.context().setOffline(true);
	try {
		// Leave and come back without a network: the counts are the Replica's, not the Server's.
		await page.locator('a[href="/vaults"]').first().click();
		await page.waitForURL("**/vaults**");
		await openDashboard(page);
		await expectCounts();
		// Sessions are online-only, so their count is unavailable rather than zero.
		await expect(stat(page, "devices")).toHaveText("—", {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
	} finally {
		await page.context().setOffline(false);
	}

	// The Dashboard no longer reads the legacy Vault list or stats at all...
	expect(
		responses.filter((response) =>
			DASHBOARD_PATHS.some((path) => response.endsWith(` GET ${path}`)),
		),
	).toEqual([]);
	// ...and the Session read goes through the Runtime's own credential.
	expect(responses.filter((response) => response.startsWith("401 "))).toEqual(
		[],
	);
});

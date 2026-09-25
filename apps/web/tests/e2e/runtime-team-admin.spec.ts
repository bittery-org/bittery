import type { Page } from "@playwright/test";
import { nanoid } from "nanoid";
import {
	expect,
	generateTestUser,
	signIn,
	signUp,
	type TestUser,
	test,
} from "../fixtures/auth";
import { activateTeamPlan } from "../fixtures/billing";
import { uiText } from "../fixtures/messages";
import { openTeamPage, openTeamTab } from "../fixtures/team";
import { toastWithText, VAULT_READY_TIMEOUT_MS } from "../fixtures/vault";

/**
 * Ticket 113: Team rename and Team delete after Runtime Sign-in. Both are closed, online-only
 * Runtime commands; the Session never leaves the Runtime, so the legacy client would answer
 * 401 here. The rename runs first because deleting consumes the Team.
 *
 * One Team-plan signup for the file: it is the only way to own an organisation Team, and a
 * Team can be deleted only while its owner is its only member and it holds no Team Vault -
 * which is exactly what a fresh signup has.
 */

test.describe.configure({ mode: "serial" });

const TEST_BUDGET_MS = 240_000;

let owner: TestUser;
let teamName: string;

test.beforeAll(async ({ browser }) => {
	test.setTimeout(300_000);
	const context = await browser.newContext();
	try {
		owner = await signUp(await context.newPage(), generateTestUser(), {
			plan: "team",
		});
	} finally {
		await context.close();
	}
	activateTeamPlan(owner.email);
	teamName = owner.organizationName;
});

interface TeamRequest {
	method: string;
	path: string;
	body: string | null;
	status?: number;
}

/** Team command requests and every 401, including the Runtime Worker's own requests. */
function recordTeamTraffic(page: Page) {
	const commands: TeamRequest[] = [];
	const unauthorized: string[] = [];
	page.on("request", (request) => {
		const path = new URL(request.url()).pathname;
		if (request.method() !== "GET" && /^\/api\/v1\/teams\/[^/]+$/.test(path)) {
			const entry: TeamRequest = {
				method: request.method(),
				path,
				body: request.postData(),
			};
			commands.push(entry);
			void request.response().then((response) => {
				if (response) entry.status = response.status();
			});
		}
	});
	page.on("response", (response) => {
		const path = new URL(response.url()).pathname;
		if (response.status() === 401 && path.startsWith("/api/"))
			unauthorized.push(`${response.request().method()} ${path}`);
	});
	return { commands, unauthorized };
}

test("a Team rename succeeds through the Runtime and the Team page shows it", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, owner);
	const traffic = recordTeamTraffic(page);
	await openTeamPage(page);
	await expect(page.getByRole("heading", { name: teamName })).toBeVisible();

	await openTeamTab(page, "team_page_tab_settings");
	await page
		.getByRole("button", { name: uiText("team_settings_button_edit") })
		.click();
	const renamed = `Renamed Org ${nanoid(6)}`;
	await page.locator("#teamName").fill(`  ${renamed}  `);
	await page
		.getByRole("button", { name: uiText("team_settings_button_save") })
		.click();
	await expect(
		toastWithText(page, uiText("team_settings_toast_name_updated")),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect(page.getByRole("heading", { name: renamed })).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});

	// Core sent exactly one merge patch carrying only the trimmed name.
	await expect.poll(() => traffic.commands.at(-1)?.status).toBe(200);
	expect(traffic.commands).toHaveLength(1);
	expect(traffic.commands[0]?.method).toBe("PATCH");
	expect(JSON.parse(traffic.commands[0]?.body ?? "null")).toEqual({
		name: renamed,
	});
	expect(traffic.unauthorized).toEqual([]);
	teamName = renamed;
});

test("a Team delete succeeds through the Runtime and leaves the owner a Team of their own", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signIn(page, owner);
	const traffic = recordTeamTraffic(page);
	await openTeamPage(page);
	await expect(page.getByRole("heading", { name: teamName })).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});

	await openTeamTab(page, "team_page_tab_settings");
	await page
		.getByRole("button", { name: uiText("team_delete_dialog_trigger") })
		.click();
	await page.locator("#confirmTeamName").fill(teamName);
	await page
		.getByRole("button", { name: uiText("team_delete_dialog_action_confirm") })
		.click();
	await expect(
		toastWithText(page, uiText("team_delete_dialog_toast_deleted")),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });

	// The Server gave the owner a fresh personal Team; the page reads it afresh and the
	// deleted Team is gone. Nothing was written locally in its place.
	await expect(page).toHaveURL(/\/team$/);
	await expect(
		page.getByRole("tab", { name: uiText("team_page_tab_members") }),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect(page.getByRole("heading", { name: teamName })).toHaveCount(0, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});

	await expect.poll(() => traffic.commands.at(-1)?.status).toBe(200);
	expect(traffic.commands.map(({ method }) => method)).toEqual(["DELETE"]);
	expect(traffic.commands[0]?.body ?? null).toBeNull();
	expect(traffic.unauthorized).toEqual([]);
});

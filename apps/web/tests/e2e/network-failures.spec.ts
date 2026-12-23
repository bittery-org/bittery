import type {
	BrowserContext,
	Locator,
	Page,
	Request,
	Response,
} from "@playwright/test";
import { nanoid } from "nanoid";
import {
	expect,
	generateTestUser,
	signIn,
	signUp,
	type TestUser,
	test,
} from "../fixtures/auth";
import { uiText } from "../fixtures/messages";
import {
	ApiErrors,
	createNetworkSimulator,
	type NetworkSimulator,
} from "../fixtures/network-helpers";
import {
	createItem,
	createVault,
	gotoRoute,
	itemRow,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

/**
 * What a person reads when the API misbehaves: unreachable, slow, failing once,
 * answering 500 / 503 / 429, and never answering at all.
 *
 * A Vault opens from the data on this Device, so none of that takes its Items
 * away. What still needs the Server on that page is its member list.
 *
 * ONE signup for the whole file, on a throwaway context, and one context every
 * test then shares. Nothing here changes a credential, and the route
 * interceptions are per-page, so `clearInterceptions()` between tests puts the
 * page back to a working baseline for the price of one navigation.
 *
 * Every failure here is injected at the transport, never with `setOffline()`.
 * The web app is served by the Vite dev server on another port and code-splits
 * every route, so cutting the whole context off the network stops the route
 * chunk from ever loading: the app renders nothing and there is no offline
 * behaviour left to observe. Blocking the API origin is the condition being
 * tested - the server is gone, the client is not.
 */

/** The API the cloud project boots on; see `playwright.config.ts`. */
const API_ORIGIN = "http://localhost:3010";

/** Every request the app makes to the API. */
const API_URL_PATTERN = `${API_ORIGIN}/**`;

/** Signup, WASM key generation, the seed item and one SRP sign-in. */
const SETUP_BUDGET_MS = 420000;

/**
 * TanStack Query retries a failed query three times with a 1s/2s/4s backoff
 * before the cache's `onError` toasts, so every error surface here is ~7s of
 * retrying away even when the transport fails instantly.
 */
const ERROR_SURFACE_TIMEOUT_MS = 60000;

const suffix = nanoid(6);
const seedTitle = `Network Seed ${suffix}`;

let context: BrowserContext;
let page: Page;
let simulator: NetworkSimulator;
let vaultId: string;

/**
 * The toast Sonner marks with destructive text. `data-type` is always "default",
 * so the destructive child is the only thing that tells an error toast apart,
 * and `.first()` because one failed render can raise several.
 */
function errorToast(target: Page): Locator {
	return target
		.locator("[data-sonner-toast]")
		.filter({ has: target.locator(".text-destructive") })
		.first();
}

/**
 * Wait for the error toast and hover it.
 *
 * Sonner drops a toast four seconds after it appears and pauses that timer while
 * the pointer is over it, so hovering is what keeps a whole block of assertions
 * about one toast from racing its own dismissal.
 */
async function pinnedErrorToast(): Promise<Locator> {
	const toast = errorToast(page);
	await expect(toast).toBeVisible({ timeout: ERROR_SURFACE_TIMEOUT_MS });
	await toast.hover();
	return toast;
}

/** The label the query cache hangs on every error toast (`apps/web/src/router.tsx`). */
const RETRY_ACTION_LABEL = uiText("server_read_retry");

/** One text for a Server that cannot be reached and for one that has a problem. */
const SERVER_PROBLEM = uiText("error_server_problem");

test.beforeAll(async ({ browser }) => {
	test.setTimeout(SETUP_BUDGET_MS);

	const setupContext = await browser.newContext();
	let user: TestUser;
	try {
		const setupPage = await setupContext.newPage();
		user = await signUp(setupPage, generateTestUser());
		vaultId = await createVault(setupPage, `Network Vault ${suffix}`);
		await createItem(setupPage, "login", async (sheet) => {
			await sheet.locator("#title").fill(seedTitle);
			await sheet.locator("#username").fill(`network_${suffix}`);
			await sheet.locator("#password").fill(`Network-Pass-${suffix}!`);
		});
		// The other browser gets the Item from the Server.
		await expect(
			setupPage.getByTestId("item-detail-status-pending"),
		).toHaveCount(0);
	} finally {
		await setupContext.close();
	}

	context = await browser.newContext();
	page = await context.newPage();
	simulator = createNetworkSimulator(page);
	await signIn(page, user);
});

// Every test comes to the Vault page from another one, without the toast of the test before.
test.beforeEach(async () => {
	await page.mouse.move(0, 0);
	await expect(errorToast(page)).toHaveCount(0);
	await gotoRoute(page, "/home", page.getByTestId("stat-vaults"));
});

test.afterEach(async () => {
	await simulator.clearInterceptions();
	await page.unrouteAll({ behavior: "ignoreErrors" });
});

test.afterAll(async () => {
	await context?.close();
});

/** The one request the Vault page needs the Server for. */
function membersEndpoint(): string {
	return `/api/v1/vaults/${vaultId}/members`;
}

/** Ask for the members, as opening their dialog does, and close the dialog again. */
async function askForMembers(): Promise<void> {
	await page.getByTestId("vault-menu-button").click();
	await page
		.getByRole("menuitem", {
			name: uiText("vaults_detail_tab_members"),
			exact: true,
		})
		.click();
	const dialog = page.getByRole("dialog", {
		name: uiText("vaults_nav_members_dialog_title"),
	});
	await expect(dialog).toBeVisible();
	await page.keyboard.press("Escape");
	await expect(dialog).toBeHidden();
}

/** Prove the vault route works right now, which also clears any stale toast. */
async function expectVaultRouteHealthy(): Promise<void> {
	// A toast stays as long as the pointer is over it.
	await page.mouse.move(0, 0);
	await gotoRoute(page, `/vaults/${vaultId}`, itemRow(page, seedTitle));
	await expect(itemRow(page, seedTitle)).toBeVisible();
	await expect(errorToast(page)).toHaveCount(0);
}

test("an unreachable API surfaces as an error toast with a retry action, and retrying recovers", async () => {
	test.setTimeout(SETUP_BUDGET_MS);
	await simulator.simulateDnsFailure(API_URL_PATTERN);

	await gotoRoute(page, `/vaults/${vaultId}`, itemRow(page, seedTitle));
	await askForMembers();
	const toast = await pinnedErrorToast();
	await expect(toast).toContainText(SERVER_PROBLEM);

	const retry = toast.getByRole("button", { name: RETRY_ACTION_LABEL });
	await expect(retry).toBeVisible();

	// The retry action invalidates every query, so the same page recovers without
	// a reload once the API answers again.
	await simulator.clearInterceptions();
	const members = page.waitForResponse(
		(response) =>
			new URL(response.url()).pathname === membersEndpoint() && response.ok(),
	);
	await retry.click();
	await members;
	await expectVaultRouteHealthy();
});

test("a page that needs the Server says so when it is gone, and opens on the next try", async () => {
	test.setTimeout(SETUP_BUDGET_MS);
	await simulator.simulateDnsFailure(API_URL_PATTERN);
	const offline = page.getByTestId("server-read-offline");
	await gotoRoute(page, "/billing", offline);
	await expect(offline).toContainText(uiText("server_read_offline_title"));

	await simulator.clearInterceptions();
	await offline.getByRole("button", { name: RETRY_ACTION_LABEL }).click();
	await expect(
		page.getByRole("heading", { name: uiText("billing_page_heading") }),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
});

test("a slow API keeps nobody waiting for a Vault, and is not an error", async () => {
	test.setTimeout(SETUP_BUDGET_MS);
	await simulator.simulateSlowNetwork(5000);
	// What the page before had asked for may still arrive.
	const asked = new Set<Request>();
	const remember = (request: Request) => asked.add(request);
	let answers = 0;
	const count = (response: Response) => {
		if (asked.has(response.request())) answers += 1;
	};
	page.on("request", remember);
	page.on("response", count);
	try {
		const members = page.waitForResponse(
			(response) => new URL(response.url()).pathname === membersEndpoint(),
			{ timeout: ERROR_SURFACE_TIMEOUT_MS },
		);
		await gotoRoute(page, `/vaults/${vaultId}`, itemRow(page, seedTitle));
		// The Items were there before the Server had said anything.
		expect(answers).toBe(0);
		await askForMembers();
		await members;
	} finally {
		page.off("request", remember);
		page.off("response", count);
	}
	await expect(errorToast(page)).toHaveCount(0);
});

/** One attempt more than TanStack Query's three retries, so a query runs out of them. */
const DROPPED_REQUEST_BURST = 4;

test("an intermittent drop is reported but does not cost the route its data, and the next navigation recovers", async () => {
	test.setTimeout(SETUP_BUDGET_MS);

	// `simulateIntermittentConnectivity` picks its victims with `Math.random`, so
	// the drops are placed by hand instead. They all land on one endpoint: a REST
	// route fans out over several of them, and a burst spread across the fan-out
	// costs each query a single attempt, which every one of them wins back on its
	// first retry - nothing would ever be reported. The vault's member list is read
	// by a component of the route rather than by its loader, so draining its retries
	// leaves the item list to be served from the local cache.
	const droppedEndpoint = membersEndpoint();
	let abortedRequests = 0;
	await page.route(API_URL_PATTERN, async (route) => {
		if (
			new URL(route.request().url()).pathname === droppedEndpoint &&
			abortedRequests < DROPPED_REQUEST_BURST
		) {
			abortedRequests += 1;
			await route.abort("connectionfailed");
			return;
		}
		await route.continue();
	});

	await gotoRoute(page, `/vaults/${vaultId}`, itemRow(page, seedTitle));
	// Items are read from the encrypted local cache, so the route keeps its
	// contents even though the requests behind it were dropped.
	await expect(itemRow(page, seedTitle)).toBeVisible();
	await askForMembers();
	// Without this the test would pass just as well with no failure injected.
	// Polled, not read once: the cached items render long before the 1s/2s/4s
	// retry backoff has spent the burst, so the count is still climbing here.
	await expect
		.poll(() => abortedRequests, { timeout: ERROR_SURFACE_TIMEOUT_MS })
		.toBe(DROPPED_REQUEST_BURST);

	// The drop is not swallowed either: the query cache reports it.
	const toast = await pinnedErrorToast();
	await expect(toast).toContainText(SERVER_PROBLEM);

	await simulator.clearInterceptions();
	await page.unrouteAll({ behavior: "ignoreErrors" });
	await expectVaultRouteHealthy();
});

for (const failure of [
	{ name: "500", error: "INTERNAL_SERVER_ERROR", text: "error_server_problem" },
	{ name: "503", error: "SERVICE_UNAVAILABLE", text: "error_server_problem" },
	{ name: "429", error: "RATE_LIMITED", text: "error_too_often" },
] as const) {
	const { status: expectedStatus, body: expectedProblem } =
		ApiErrors[failure.error];

	test(`an API answering ${failure.name} reaches the client and surfaces as an error toast`, async () => {
		test.setTimeout(SETUP_BUDGET_MS);
		await simulator.simulateApiFailure(API_URL_PATTERN, failure.error);

		const response = page.waitForResponse(
			(candidate) =>
				candidate.url().startsWith(API_ORIGIN) &&
				candidate.status() === expectedStatus,
			{ timeout: ERROR_SURFACE_TIMEOUT_MS },
		);
		await gotoRoute(page, `/vaults/${vaultId}`, itemRow(page, seedTitle));
		await askForMembers();
		const toast = await pinnedErrorToast();
		expect((await response).status()).toBe(expectedStatus);

		// The person reads what to do. What the API wrote is for developers.
		await expect(toast).toContainText(uiText(failure.text));
		await expect(toast).not.toContainText(expectedProblem.detail);
		await expect(
			toast.getByRole("button", { name: RETRY_ACTION_LABEL }),
		).toBeVisible();
		// A server error is not an expired session: only a code the client reads as
		// UNAUTHORIZED clears the query cache and bounces to /login, and none of
		// these three do. Staying put is what keeps a 503 from signing a user out.
		await expect(page).toHaveURL(new RegExp(`/vaults/${vaultId}`));
	});
}

// Red until step 10 of ticket 124 gives requests a deadline: Core still waits forever.
test("a request that never answers is not left hanging: it ends in the same error surface", async () => {
	test.setTimeout(SETUP_BUDGET_MS);
	await page.route(API_URL_PATTERN, async (route) => {
		if (new URL(route.request().url()).pathname !== membersEndpoint())
			await route.continue();
	});

	await gotoRoute(page, `/vaults/${vaultId}`, itemRow(page, seedTitle));
	await askForMembers();
	const toast = await pinnedErrorToast();
	await expect(toast).toContainText(SERVER_PROBLEM);

	await page.unrouteAll({ behavior: "ignoreErrors" });
	await expectVaultRouteHealthy();
});

import {
	type Browser,
	expect,
	type Page,
	type Request,
} from "@playwright/test";
import {
	createInvitation,
	generateTestUser,
	saveSheet,
	showKit,
	signUp,
	test,
} from "../fixtures/auth";
import { E2E_DOOR_KEY, STRANGER } from "../fixtures/door";
import { uiText } from "../fixtures/messages";
import { createShareLink } from "../fixtures/sharing";
import {
	createItem,
	gotoRoute,
	openSetting,
	openSettings,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

/** Signup, key generation and several browsers. */
const TEST_BUDGET_MS = 420_000;
const ORIGIN = "http://localhost:3011";
const WHOLE_ADDRESS = `${ORIGIN}/open#${E2E_DOOR_KEY}`;

/** Every other spec has browsers that were here before. */
test.use({
	storageState: STRANGER,
	// A share link that nobody has copied is not left without a question.
	permissions: ["clipboard-read", "clipboard-write"],
});

const closedPage = (page: Page) =>
	page.getByRole("heading", { name: uiText("closed_title") });

/**
 * Notes what a proxy, a host or another website would see of each request, and answers whether one of the
 * secrets was in it. What stands behind a `#` is never sent, but Playwright shows it.
 */
function watch(page: Page, ...secrets: string[]) {
	const leaks: string[] = [];
	const look = (request: Request) => {
		const seen = [request.url().split("#")[0], request.headers().referer];
		for (const secret of secrets)
			if (seen.some((text) => text?.includes(secret)))
				leaks.push(`${request.method()} ${seen.join(" from ")}`);
	};
	page.context().on("request", look);
	return leaks;
}

/** A page on another host with a link to click, like a mail in a browser. */
async function comeFromAnotherSite(page: Page, link: string) {
	const site = "https://mail.example/";
	await page.route(site, (route) =>
		route.fulfill({
			contentType: "text/html",
			body: `<meta name="referrer" content="unsafe-url"><a href="${link}">Open</a>`,
		}),
	);
	await page.goto(site);
	await page.getByRole("link", { name: "Open" }).click();
}

/** To the sign-in, or to the first signup when this spec runs before all others. */
const isIn = (page: Page) =>
	page.waitForURL(/\/(login|signup)$/, { timeout: 60_000 });

const cookieOf = async (page: Page) =>
	(await page.context().cookies()).find(
		({ name }) => name === "__Host-bittery-door",
	);

test("whoever has only the short address sees a closed page, and the whole one opens", async ({
	page,
}) => {
	const leaks = watch(page, E2E_DOOR_KEY);
	for (const path of ["/", "/login", "/signup", "/recover", "/open"]) {
		await page.goto(path);
		await expect(closedPage(page)).toBeVisible({ timeout: 60_000 });
		await expect(page).toHaveURL(`${ORIGIN}/open`);
	}
	await expect(page.getByText(uiText("closed_text_missing"))).toBeVisible();

	const field = page.locator("#address");
	const problem = page.getByRole("alert");
	for (const [address, text] of [
		[ORIGIN, uiText("closed_part_missing")],
		[`${ORIGIN}/open#e2ee-2ee2`, uiText("closed_cut_off")],
		[`${ORIGIN}/open#e2ee-2ee2-e2ee-2ee2-e2ef`, uiText("closed_refused")],
		[
			`https://bittery.example/open#${E2E_DOOR_KEY}`,
			uiText("closed_other_server", { host: "bittery.example" }),
		],
	] as const) {
		await field.fill(address);
		await page.keyboard.press("Enter");
		await expect(problem).toHaveText(text);
	}
	expect(await cookieOf(page)).toBeUndefined();

	await field.fill(WHOLE_ADDRESS);
	await page.keyboard.press("Enter");
	await isIn(page);
	const cookie = await cookieOf(page);
	expect(cookie).toMatchObject({
		httpOnly: true,
		secure: true,
		sameSite: "Lax",
	});
	const days = ((cookie?.expires ?? 0) - Date.now() / 1000) / 86_400;
	expect(Math.round(days)).toBe(400);
	expect(leaks).toEqual([]);
});

test("a link that was cut off says so, and a new one works in the same tab", async ({
	page,
}) => {
	await page.goto(`/open#${E2E_DOOR_KEY.slice(0, 9)}`);
	await expect(page.getByText(uiText("closed_text_cut_off"))).toBeVisible({
		timeout: 60_000,
	});
	await expect(page).toHaveURL(`${ORIGIN}/open`);
	await page.goto(`/open#${E2E_DOOR_KEY.replace("e2ee", "e2ef")}`);
	await expect(page.getByText(uiText("closed_text_refused"))).toBeVisible();
	await page.goto(WHOLE_ADDRESS);
	await isIn(page);
	expect(page.url()).not.toContain(E2E_DOOR_KEY);
	await page.goBack();
	expect(page.url()).not.toContain(E2E_DOOR_KEY);
});

test("an Invitation from another site leads to a kit with the whole address, and nobody on the way sees it", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const user = generateTestUser();
	const token =
		createInvitation(user.email, user.organizationName).split("#")[1] ?? "";
	const leaks = watch(page, E2E_DOOR_KEY, token);
	await comeFromAnotherSite(page, `${WHOLE_ADDRESS}/${token}`);
	await page
		.getByRole("button", { name: uiText("invite_accept") })
		.click({ timeout: 60_000 });
	await page.locator("#name").fill(user.name);
	await page.locator("#password").fill(user.password);
	await page.keyboard.press("Enter");
	const sheet = page.getByRole("region", { name: uiText("kit") });
	await expect(sheet).toContainText(
		`${new URL(ORIGIN).host}/open#${E2E_DOOR_KEY}`,
	);
	const secretKey = (
		await page.getByTestId("kit-secretKey").innerText()
	).trim();
	await saveSheet(page);
	await showKit(page, secretKey);
	await page.waitForURL("**/team", { timeout: VAULT_READY_TIMEOUT_MS });
	expect(leaks).toEqual([]);
});

const openAdmin = (page: Page): Promise<void> =>
	gotoRoute(page, "/admin", page.getByTestId("who-gets-in"));

async function stranger(browser: Browser) {
	const context = await browser.newContext({ storageState: STRANGER });
	return { context, page: await context.newPage() };
}

test("a share link opens for anybody until an administrator closes them", async ({
	page,
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await page.goto(WHOLE_ADDRESS);
	await isIn(page);
	await signUp(page);

	// Once after the first sign-in, and never again.
	const offer = page.getByTestId("keep-address");
	await expect(offer).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await offer.getByRole("button", { name: uiText("ui_hide_notice") }).click();
	await expect(offer).toBeHidden();

	const title = "Guest Wi-Fi";
	await createItem(page, "login", async (form) => {
		await form.locator("#title").fill(title);
		await form.locator("#password").fill("welcome-guest");
	});
	const shareUrl = await createShareLink(page, {});
	expect(shareUrl).not.toContain(E2E_DOOR_KEY);

	const guest = await stranger(browser);
	try {
		const leaks = watch(guest.page, shareUrl.split("#")[1] ?? "");
		await comeFromAnotherSite(guest.page, shareUrl);
		await guest.page
			.getByTestId("share-reveal-button")
			.click({ timeout: 60_000 });
		await expect(guest.page.getByTestId("shared-item")).toContainText(title, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		expect(leaks).toEqual([]);
		expect(await cookieOf(guest.page)).toBeUndefined();

		await openAdmin(page);
		const door = page.getByTestId("who-gets-in");
		await expect(door.locator("[data-knocked=closed]")).toBeVisible({
			timeout: 30_000,
		});
		await expect(door.getByTestId("whole-address")).not.toContainText(
			E2E_DOOR_KEY,
		);
		await door.getByRole("button", { name: uiText("address_show") }).click();
		await expect(door.getByTestId("whole-address")).toHaveText(WHOLE_ADDRESS);

		const links = door.getByRole("switch", { name: uiText("door_links") });
		await links.click();
		await expect(door.getByText(uiText("door_links_off"))).toBeVisible();
		await guest.page.goto(shareUrl);
		await expect(guest.page.getByTestId("share-reveal-button")).toHaveCount(0);
		await expect(guest.page.getByRole("heading")).toBeVisible();
	} finally {
		// The Server is the same one for every spec.
		await page
			.getByRole("switch", { name: uiText("door_links"), checked: false })
			.click()
			.catch(() => {});
		await expect(page.getByText(uiText("door_links_on"))).toBeVisible();
		await guest.context.close();
	}
});

test("the devices page shows the address for one more device", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await page.goto(WHOLE_ADDRESS);
	await isIn(page);
	await signUp(page);
	await openSettings(page);
	await openSetting(page, "devices");
	const another = page.getByTestId("another-device");
	await expect(another.getByTestId("address-code")).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(another.getByTestId("whole-address")).toContainText("/open#");
});

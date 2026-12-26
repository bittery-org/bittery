import { createHash } from "node:crypto";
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
	closeItem,
	createItem,
	createVault,
	expectAllSent,
	gotoRoute,
	itemRow,
	itemRowTitles,
	openItem,
	openNewItem,
	openSettings,
	reloadRoute,
	toastWithText,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

/**
 * Security at `/security`: which passwords somebody should change, and the three steps from a bad one
 * to a good one.
 *
 * ONE signup for the whole file, in `beforeAll` on a throwaway context, which also seeds the Vault. The
 * page works on the client alone: zxcvbn judges each password, and equal ones belong together.
 */

/** One SRP sign-in plus a full Item fetch, decrypt and zxcvbn pass. */
const TEST_BUDGET_MS = 180_000;

/** zxcvbn scores this 0, which is below `WEAK_PASSWORD_THRESHOLD` (2). */
const WEAK_PASSWORD = "password";

/** Shared by two Items on purpose; strong enough that only the sharing is wrong with it. */
const REUSED_PASSWORD = "Th3-Reused-Vault-Passphrase-9xQ";

/** Unique and strong. */
const GOOD_PASSWORD = "G00d-Rotation-Passphrase-4kQz";

const suffix = nanoid(6);
const titles = {
	weak: `Weak ${suffix}`,
	reusedFirst: `Reused A ${suffix}`,
	reusedSecond: `Reused B ${suffix}`,
	good: `Good ${suffix}`,
};

let user: TestUser;

test.beforeAll(async ({ browser }) => {
	test.setTimeout(420_000);
	const context = await browser.newContext();
	try {
		const page = await context.newPage();
		user = await signUp(page, generateTestUser());
		await createVault(page, `Security vault ${suffix}`);

		const addLogin = (title: string, password: string) =>
			createItem(page, "login", async (sheet) => {
				await sheet.locator("#title").fill(title);
				await sheet.locator("#username").fill(`security_${suffix}`);
				await sheet.locator("#password").fill(password);
			});

		await addLogin(titles.weak, WEAK_PASSWORD);
		await addLogin(titles.reusedFirst, REUSED_PASSWORD);
		await addLogin(titles.reusedSecond, REUSED_PASSWORD);
		await addLogin(titles.good, GOOD_PASSWORD);

		// The page judges what the client decrypted, so a seed that silently lost an Item would read as
		// a wrong report rather than as a broken fixture.
		expect(await itemRowTitles(page)).toEqual(
			expect.arrayContaining(Object.values(titles)),
		);
		await expectAllSent(page);
	} finally {
		await context.close();
	}
});

test("a leaked password is found after somebody has turned the check on, and a padded one is not", async ({
	page,
	context,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const sha1 = (password: string) =>
		createHash("sha1").update(password).digest("hex").toUpperCase();
	const asked: string[] = [];
	await context.route("https://api.pwnedpasswords.com/**", async (route) => {
		const request = route.request();
		asked.push(new URL(request.url()).pathname);
		const beginning = request.url().slice(-5);
		const lines = [
			[sha1(REUSED_PASSWORD), 41],
			// It fills the answer up and is in no leak.
			[sha1(GOOD_PASSWORD), 0],
			[beginning.padEnd(40, "0"), 0],
		] as const;
		await route.fulfill({
			headers: { "access-control-allow-origin": "*" },
			contentType: "text/plain",
			body: lines
				.filter(([hash]) => hash.startsWith(beginning))
				.map(([hash, count]) => `${hash.slice(5)}:${count}`)
				.join("\r\n"),
		});
	});
	await signIn(page, user);
	const check = page.getByTestId("leak-check");
	await gotoRoute(page, "/security", check);
	await expect(check).toContainText(uiText("leaks_off"));
	expect(asked).toEqual([]);

	await check.getByRole("button", { name: uiText("leaks_turn_on") }).click();
	const urgent = page.getByRole("list", { name: uiText("security_leaked") });
	await expect(urgent.getByTestId("password-row")).toHaveCount(2, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(urgent).toContainText(titles.reusedFirst);
	await expect(urgent).toContainText(titles.reusedSecond);
	await expect(check).toContainText("Data leaks last checked on");
	await expect(check).not.toContainText("not checked yet", {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(page.getByRole("main")).not.toContainText(titles.good);
	for (const path of asked) expect(path).toMatch(/^\/range\/[0-9A-F]{5}$/);

	await check.getByRole("button", { name: uiText("leaks_turn_off") }).click();
	await expect(check).toContainText(uiText("leaks_off"));
	await expect(urgent).toHaveCount(0);
});

test("whoever turns the icons of websites off sends no request for one, on no page", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const asked: string[] = [];
	page.on("request", (request) => {
		const { pathname } = new URL(request.url());
		if (pathname.startsWith("/favicon/")) asked.push(pathname);
	});
	await signIn(page, user);
	const title = `Icons ${suffix}`;
	await createItem(page, "login", async (sheet) => {
		await sheet.locator("#title").fill(title);
		await sheet.locator("#url").fill("icons.example");
	});
	await expect.poll(() => asked).toContain("/favicon/icons.example");
	await expectAllSent(page);

	await openSettings(page);
	const icons = page.getByTestId("website-icons");
	await expect(icons).toBeChecked();
	await icons.click();
	await expect(icons).not.toBeChecked();
	asked.length = 0;

	// A new page has nothing in its memory.
	await reloadRoute(page, "/settings", user.password, icons);
	await expect(icons).not.toBeChecked();
	const row = itemRow(page, title);
	await gotoRoute(page, "/vaults", row);
	await expect(row.locator("[data-look=letter]")).toBeVisible();
	await openItem(page, title);
	await closeItem(page);
	await gotoRoute(page, "/security", page.getByTestId("password-row").first());
	const form = await openNewItem(page, "login");
	await form.locator("#title").fill("Another one");
	await form.locator("#url").fill("another.example");
	// Longer than the form waits for the end of an address.
	await page.waitForTimeout(1_000);
	expect(asked).toEqual([]);
});

test("Security says which passwords to change, and leads from a bad one to a good one", async ({
	page,
	context,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await context.grantPermissions(["clipboard-read", "clipboard-write"]);
	await signIn(page, user);

	// One is easy to guess, and one of the two with the same password may keep it.
	const twoToDo = page.getByRole("heading", {
		level: 1,
		name: uiText("security_change", { count: 2 }),
	});
	await gotoRoute(page, "/security", twoToDo);
	const same = page.getByRole("list", {
		name:
			uiText("security_same_in", {
				count: 2,
				vault: `Security vault ${suffix}`,
			}) + uiText("security_same_one_is_enough"),
	});
	await expect(same.getByTestId("password-row")).toHaveCount(2);
	await expect(same).toContainText(titles.reusedFirst);
	await expect(same).toContainText(titles.reusedSecond);
	const guessable = page.getByRole("list", {
		name: uiText("security_guessable"),
	});
	await expect(guessable.getByTestId("password-row")).toHaveCount(1);
	await expect(guessable).toContainText(titles.weak);
	await expect(page.getByRole("main")).not.toContainText(titles.good);

	// The new password only counts once it is saved here. Until then it waits, also behind a closed card.
	await guessable.getByRole("button", { name: titles.weak }).click();
	const card = page.getByTestId("change-password-card");
	await card.getByRole("button", { name: uiText("change_go_on") }).click();
	await card.getByRole("button", { name: uiText("change_copy_new") }).click();
	const made = await page.evaluate(() => navigator.clipboard.readText());
	expect(made).toHaveLength(16);
	await page.keyboard.press("Escape");
	await expect(card).toBeHidden();
	await expect(toastWithText(page, uiText("change_waits_here"))).toBeVisible();
	await expect(guessable).toContainText(uiText("change_waits"));

	// It also outlasts a new start, and the steps go on where they were.
	await reloadRoute(page, "/security", user.password, twoToDo);
	await expect(guessable).toContainText(uiText("change_waits"));
	await guessable.getByRole("button", { name: titles.weak }).click();
	await expect(card).toContainText(made);
	await page.getByTestId("save-new-password").click();
	await expect(toastWithText(page, uiText("change_saved"))).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(
		page.getByRole("heading", {
			level: 1,
			name: uiText("security_change_one"),
		}),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await expect(guessable).toHaveCount(0);

	// From one of the two with the same password there is a way here as well.
	await page.locator('a[href="/vaults"]').first().click();
	await page
		.getByTestId("item-row")
		.filter({ hasText: titles.reusedFirst })
		.click();
	await page.getByTestId("item-edit-button").click();
	await page.getByTestId("make-password").click();
	await page
		.getByRole("button", { name: uiText("form_password_adjust") })
		.click();
	await expect(page.getByTestId("made-earlier")).toContainText(made);
	await page.getByTestId("item-form-cancel-button").click();
	await page.getByRole("button", { name: uiText("form_leave") }).click();
	await page.getByRole("link", { name: uiText("password_change_now") }).click();
	await card.getByRole("button", { name: uiText("change_go_on") }).click();
	await card.getByRole("button", { name: uiText("change_copy_new") }).click();
	await page.getByTestId("save-new-password").click();
	await expect(
		page.getByRole("heading", {
			level: 1,
			name: uiText("security_all_strong"),
		}),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
});

import type { Page } from "@playwright/test";
import {
	expect,
	generateTestUser,
	signIn,
	signUp,
	type TestUser,
	test,
} from "../fixtures/auth";
import { KNOWS_THE_ADDRESS } from "../fixtures/door";
import { uiText } from "../fixtures/messages";
import { openWithSavedPassword } from "../fixtures/saved-password";
import {
	addLine,
	createItem,
	createVault,
	type ItemCategory,
	openNewItem,
	openSetting,
	openSettings,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

/** Somebody has saved the master password in their browser. It may help them in, and nowhere else. */

/** What the browser has put into the fields on the page. It shows it once somebody has touched the page. */
async function filledIn(page: Page): Promise<string[]> {
	// Nothing says that a browser has decided to fill nothing in, so it gets the time it needs elsewhere.
	await page.waitForTimeout(1000);
	await page.keyboard.press("Shift");
	return page
		.locator("input, textarea")
		.evaluateAll((fields) =>
			fields
				.filter((field) => field.matches(":autofill"))
				.map((field) => field.id || field.outerHTML),
		);
}

test("a saved master password reaches no Item and no setting", async ({
	baseURL,
	browser,
}) => {
	test.setTimeout(240_000);
	if (!baseURL) throw new Error("The browser needs the address of the app.");
	const first = await browser.newContext();
	const user: TestUser = await signUp(
		await first.newPage(),
		generateTestUser(),
	);
	await first.close();

	const { context, close } = await openWithSavedPassword(
		{ origin: baseURL, username: user.email, password: user.password },
		{ baseURL, viewport: { width: 1280, height: 800 }, locale: "en-US" },
	);
	try {
		await context.addCookies(KNOWS_THE_ADDRESS.cookies);
		const page = await context.newPage();
		await signIn(page, user);
		// The browser does it here, wherever a form lets it. So this test would see it below too.
		const other = await context.newPage();
		await other.goto("/login");
		await expect(other.locator("#password")).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await other.evaluate(() => {
			document.body.innerHTML =
				'<form><input id="name" autocomplete="off"><input id="secret" type="password" autocomplete="off"></form>';
		});
		await expect.poll(() => filledIn(other)).toEqual(["name", "secret"]);
		await other.close();

		await createVault(page, "Filled by nobody");
		await createItem(page, "login", (form) =>
			form.locator("#title").fill("Without a password"),
		);
		await page.getByTestId("item-edit-button").click();
		await expect(page.locator("#password")).toBeVisible();
		expect(await filledIn(page)).toEqual([]);
		await expect(page.locator("#password")).toHaveValue("");
		await expect(page.locator("#username")).toHaveValue("");
		await page.keyboard.press("Escape");
		await page.keyboard.press("Escape");

		const kinds: ItemCategory[] = ["login", "credit-card", "identity", "totp"];
		for (const kind of kinds) {
			const form = await openNewItem(page, kind);
			if (kind === "login") await addLine(page, uiText("form_own_field"));
			expect(await filledIn(page), kind).toEqual([]);
			await page.keyboard.press("Escape");
			await expect(form).toBeHidden();
		}

		await openSettings(page);
		for (const setting of ["password", "export", "delete"] as const) {
			await openSetting(page, setting);
			expect(await filledIn(page), setting).toEqual([]);
			await page.keyboard.press("Escape");
		}
	} finally {
		await close();
	}
});

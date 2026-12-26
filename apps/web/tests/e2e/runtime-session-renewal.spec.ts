import {
	expect,
	generateTestUser,
	signIn,
	signUp,
	test,
} from "../fixtures/auth";
import {
	createItem,
	createVault,
	openVault,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

const MINUTE_MS = 60_000;

/**
 * Core renews a Session when half of its time is over. The Server is the real one, and only the end
 * that it names is moved closer.
 */
test("a Session is renewed while somebody works, also when the first answer is lost", async ({
	browser,
	page: firstPage,
}) => {
	test.setTimeout(180000);
	const user = await signUp(firstPage, generateTestUser());
	const vaultId = await createVault(firstPage, "Renewed");

	const context = await browser.newContext();
	try {
		await context.route(
			"**/api/v1/auth/login-attempts/*/finish",
			async (route) => {
				const response = await route.fetch();
				const expiresAt = new Date(Date.now() + 2 * MINUTE_MS).toISOString();
				const json = { ...(await response.json()), expiresAt };
				await route.fulfill({ response, json });
			},
		);
		let renewals = 0;
		let wasRenewed = false;
		await context.route("**/api/v1/sessions/current/refresh", async (route) => {
			renewals += 1;
			if (renewals > 1) return route.continue();
			// The Server has renewed the Session, and this Device does not hear of it.
			wasRenewed = (await route.fetch()).ok();
			await route.abort("connectionreset");
		});
		const refused: string[] = [];
		context.on("response", (response) => {
			if (response.status() === 401) refused.push(response.url());
		});
		const usedByWrites: (string | undefined)[] = [];
		context.on("request", (request) => {
			if (request.method() === "PUT")
				usedByWrites.push(request.headers().authorization);
		});

		const page = await context.newPage();
		await signIn(page, user);
		await openVault(page, vaultId);
		const save = async (title: string) => {
			await createItem(page, "login", (sheet) =>
				sheet.locator("#title").fill(title),
			);
			await expect(page.getByTestId("item-detail-status-pending")).toHaveCount(
				0,
				{ timeout: VAULT_READY_TIMEOUT_MS },
			);
		};
		await save("Before");
		expect(renewals).toBe(0);

		// The clock of Core, which runs in the Worker of the page.
		for (const worker of page.workers())
			await worker.evaluate((by) => {
				const now = Date.now.bind(Date);
				Date.now = () => now() + by;
			}, MINUTE_MS);
		await save("Meanwhile");
		await expect.poll(() => renewals).toBe(2);
		expect(wasRenewed).toBe(true);
		await save("After");

		expect(refused).toEqual([]);
		expect(usedByWrites.at(-1)).toBeTruthy();
		expect(usedByWrites.at(-1) === usedByWrites[0]).toBe(false);
		await expect(page.getByTestId("session-ended-notice")).toBeEmpty();
	} finally {
		await context.close();
	}
});

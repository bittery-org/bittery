/** What goes from a page into Bittery, and servers that ask before they show one. */

import { expect, test } from "@playwright/test";
import {
	accountId,
	browser,
	expectItems,
	openWindow,
	PASSWORD,
	session,
	signingIn,
	unlock,
	useExtension,
	website,
	withWindow,
} from "./extension";

useExtension({ isSignedIn: true });

test("after signing in it asks once whether to save what is new", async () => {
	const helper = await openWindow();
	const page = await browser.newPage();
	const { card, words, signIn, answer, saved } = signingIn(page, helper);
	await signIn("first secret");
	await expect.poll(words).toContain("Save login?");
	expect(await words()).toContain("only for you");
	expect(await words()).not.toContain("first secret");
	expect(await page.content()).not.toContain("mira@example.com");
	await answer("Not now");
	await expect.poll(card).toBeUndefined();
	await page.waitForTimeout(1_500);
	expect(card()).toBeUndefined();
	expect(await saved()).toEqual([]);

	await signIn("first secret");
	await answer("Save");
	await expect.poll(saved).toEqual([["mira@example.com", "first secret"]]);
	await expect.poll(words).toContain("Saved in Personal");
	await answer("Undo");
	await expect.poll(saved).toEqual([]);
	await expect.poll(card).toBeUndefined();
	await signIn("first secret");
	await answer("Save");
	await expect.poll(saved).toEqual([["mira@example.com", "first secret"]]);

	await signIn("second secret");
	await answer("Change");
	await expect.poll(saved).toEqual([["mira@example.com", "second secret"]]);
	await answer("Undo");
	await expect.poll(saved).toEqual([["mira@example.com", "first secret"]]);
	await signIn("second secret");
	await answer("Change");
	await expect.poll(saved).toEqual([["mira@example.com", "second secret"]]);
	// Nobody takes it back, so the note goes by itself.
	await expect.poll(card, { timeout: 15_000 }).toBeUndefined();

	// It is known now.
	await signIn("second secret");
	await page.waitForTimeout(2_500);
	expect(card()).toBeUndefined();
	await page.close();
	await helper.close();
});

test("the question stays in a small window, and Escape answers it", async () => {
	const helper = await openWindow();
	const page = await browser.newPage();
	await page.setViewportSize({ width: 320, height: 256 });
	const { card, words, signIn } = signingIn(page, helper);
	await signIn("another secret");
	await expect.poll(words).toContain("password");
	const box = await (await card()?.frameElement())?.boundingBox();
	expect(box?.x).toBeGreaterThanOrEqual(0);
	expect((box?.x ?? 0) + (box?.width ?? 999)).toBeLessThanOrEqual(320);
	expect((box?.y ?? 0) + (box?.height ?? 999)).toBeLessThanOrEqual(256);
	// What is further down scrolls in the frame, and a click on it counts.
	const later = card()?.getByRole("button", { name: "Not now" });
	await later?.scrollIntoViewIfNeeded();
	await page.waitForTimeout(800);
	await later?.click();
	await expect.poll(card).toBeUndefined();

	await signIn("another secret");
	await expect.poll(words).toContain("password");
	await card()?.getByRole("button", { name: "Not now" }).focus();
	await page.keyboard.press("Escape");
	await expect.poll(card).toBeUndefined();
	await page.close();
	await helper.close();
});

test("in a window too small to read the question no click answers it", async () => {
	const helper = await openWindow();
	const page = await browser.newPage();
	const { card, words, signIn, saved } = signingIn(page, helper);
	const before = await saved();
	expect(before).toHaveLength(1);
	await page.setViewportSize({ width: 100, height: 100 });
	await signIn("a secret nobody has seen");
	await expect.poll(words).toContain("Change password?");
	const change = card()?.getByRole("button", { name: "Change", exact: true });
	await change?.scrollIntoViewIfNeeded();
	await page.waitForTimeout(1_000);
	await change?.click({ force: true });
	await page.waitForTimeout(1_000);
	expect(await saved()).toEqual(before);
	expect(await words()).toContain("Change password?");
	await page.close();
	await helper.close();
});

test("somebody new signs in over two pages, and nobody else's login is touched", async () => {
	await withWindow(async ({ page, helper }) => {
		const { signIn, words, answer, saved } = signingIn(page, helper);
		const { port } = new URL(website.url);
		await signIn("one", "segelclub");
		await expect.poll(words).toContain("mira@example.com");
		await answer("Save");
		await expect.poll(words).toContain("Saved in Personal");
		await page.goto(`http://segelclub.localhost:${port}/steps/name`);
		await page.fill("[name=user]", "new.person");
		await page.keyboard.press("Escape");
		await page.click("button");
		await page.waitForURL("**/steps/password**");
		// This page does not say who it is.
		await page.evaluate(() => document.querySelector("[name=user]")?.remove());
		await page.fill("[name=password]", "two");
		await page.keyboard.press("Escape");
		await page.click("button");
		await expect.poll(words).toContain("new.person");
		await answer("Save");
		await expect.poll(words).toContain("Saved in Personal");
		const all = await saved("Segelclub");
		expect(all.sort()).toEqual([
			["mira@example.com", "one"],
			["new.person", "two"],
		]);
	});
});

test("a strong password is saved by itself, but only once the website has taken it", async () => {
	await withWindow(async ({ page, helper, text, click }) => {
		const { card, words, answer, saved } = signingIn(page, helper);
		const { port } = new URL(website.url);
		const join = async (path: string) => {
			await page.goto(`http://radrunde.localhost:${port}/${path}`);
			await page.fill("[name=email]", "mira@example.com");
			await page.click("[name=password]");
			await expect.poll(() => card() !== undefined).toBe(true);
			const row = card()?.getByRole("menuitem");
			// The field takes no more.
			await expect.poll(words).toContain("12 characters");
			await row?.hover();
			await page.waitForTimeout(800);
			await row?.click();
			const password = page.locator("[name=password]");
			await expect(password).toHaveValue(/^.{12}$/);
			const made = await password.inputValue();
			await expect(page.locator("[name=again]")).toHaveValue(made);
			await page.click("button");
			await page.waitForLoadState();
			return made;
		};

		const refused = await join("join?refused");
		await page.waitForTimeout(2_500);
		expect(card()).toBeUndefined();
		expect(await saved("Radrunde")).toEqual([]);
		// Nobody is left without it.
		await page.bringToFront();
		await helper.evaluate(() => chrome.action.openPopup());
		await click("Make a password");
		await expect.poll(text).toContain(refused);
		expect(await text()).toContain("Use on the page");
		await helper.evaluate(() =>
			chrome.extension.getViews({ type: "popup" })[0]?.close(),
		);

		const made = await join("join");
		await expect.poll(words).toContain("Saved in Personal");
		expect(await saved("Radrunde")).toEqual([["mira@example.com", made]]);
		await answer("Change");
		await expect.poll(words).toContain("Which vault?");
		await answer("Save");
		await expect.poll(words).toContain("Saved in Personal");
		await answer("Undo");
		await expect.poll(() => saved("Radrunde")).toEqual([]);
	});
});

test("where somebody never wants it, nobody asks", async () => {
	const helper = await openWindow();
	const page = await browser.newPage();
	const { card, signIn, answer } = signingIn(page, helper);
	await signIn("a secret", "wanderweg");
	await answer("Never for this page");
	await expect.poll(card).toBeUndefined();
	await signIn("another secret", "wanderweg");
	await page.waitForTimeout(2_500);
	expect(card()).toBeUndefined();
	const quiet = await helper.evaluate(
		(id) => window.client.quietWebsites(id),
		await accountId(helper),
	);
	expect(quiet).toEqual([
		`http://wanderweg.localhost:${new URL(website.url).port}`,
	]);
	await page.close();
	await helper.close();
});

test("what somebody typed while it was locked waits until it is open", async () => {
	await withWindow(async ({ page, helper, text, click, type }) => {
		const { card, words, signIn, answer, saved } = signingIn(page, helper);
		await helper.evaluate(
			(id) => window.client.lock(id),
			await accountId(helper),
		);
		await expect.poll(() => session(helper)).toBe("locked");
		await signIn("third secret");
		await expect.poll(words).toContain("Save login?");
		await answer("Unlock");
		await expect.poll(text).toContain("Hello, Mira");
		await type(PASSWORD);
		await click("Unlock");
		await expect.poll(() => session(helper)).toBe("unlocked");
		await helper.evaluate(() =>
			chrome.extension.getViews({ type: "popup" })[0]?.close(),
		);
		// Unlocking alone changes nothing. The question is there again, and knows more now.
		await expect.poll(words).toContain("Change password?");
		expect(await saved()).toEqual([["mira@example.com", "second secret"]]);
		await answer("Change");
		await expect.poll(saved).toEqual([["mira@example.com", "third secret"]]);
		await expect.poll(card, { timeout: 15_000 }).toBeUndefined();
	});
});

test("with several logins the person says which one gets the new password", async () => {
	const helper = await openWindow();
	const page = await browser.newPage();
	const { card, words, signIn, answer, saved } = signingIn(page, helper);
	const { port } = new URL(website.url);
	await expectItems(helper);
	await helper.evaluate(
		async ({ accountId, url }) => {
			const items = window.client.items(accountId).getSnapshot();
			if (items.state !== "ready") throw new Error("nothing is here");
			await window.client.createItem({
				accountId,
				vaultId: items.value.vaults[0]?.vaultId ?? "",
				draft: {
					category: "login",
					data: {
						title: "Kornblume for two",
						url,
						username: "mira@example.com",
						password: "shared secret",
						customFields: [],
						tags: [],
					},
				},
			});
		},
		{
			accountId: await accountId(helper),
			url: `http://kornblume.localhost:${port}`,
		},
	);
	await signIn("fourth secret");
	await expect.poll(words).toContain("Which login do you mean?");
	const change = card()?.getByRole("button", { name: "Change", exact: true });
	expect(await change?.isDisabled()).toBe(true);
	await card()?.getByRole("radio").nth(1).check();
	await answer("Change");
	const all = async () => [
		...(await saved()).flat(),
		...(await saved("Kornblume for two")).flat(),
	];
	// One of the two, and nothing else.
	await expect
		.poll(
			async () => (await all()).filter((it) => it === "fourth secret").length,
		)
		.toBe(1);
	expect(
		(await all()).filter((it) =>
			["third secret", "shared secret"].includes(String(it)),
		),
	).toHaveLength(1);
	await page.close();
	await helper.close();
});

test("a server that asks before its page gets only what somebody gives it", async () => {
	await withWindow(async ({ page, helper, text, click, type }) => {
		const { port } = new URL(website.url);
		const at = (host: string, path = "staff") =>
			`http://${host}.localhost:${port}/${path}`;
		const { saved, words } = signingIn(page, helper);
		await expectItems(helper);
		const add = async (host: string, title: string, password: string) =>
			helper.evaluate(
				async ({ accountId, url, title, password }) => {
					const items = window.client.items(accountId).getSnapshot();
					if (items.state !== "ready") throw new Error("nothing is here");
					await window.client.createItem({
						accountId,
						vaultId: items.value.vaults[0]?.vaultId ?? "",
						draft: {
							category: "login",
							data: {
								title,
								url,
								username: "agency",
								password,
								customFields: [],
								tags: [],
							},
						},
					});
				},
				{ accountId: await accountId(helper), url: at(host), title, password },
			);
		const heading = page.getByRole("heading", { name: "Only for staff" });
		const knocks = (host: string) =>
			website.knocks.filter((it) => it.startsWith(`${host}.localhost `));
		await page.bringToFront();

		// Refused: it goes there once, and somebody can correct it.
		await add("stage", "Stage", "old");
		const first = page.goto(at("stage"));
		await expect.poll(text).toContain("before it shows the page");
		expect(await text()).toContain("agency");
		expect(await text()).not.toContain("old");
		expect(knocks("stage")).toEqual(["stage.localhost "]);
		const focus = () =>
			helper.evaluate(() => {
				const [view] = chrome.extension.getViews({ type: "popup" });
				const at = view?.document.activeElement;
				return at?.getAttribute("role") ?? at?.closest("button")?.textContent;
			});
		await expect.poll(focus).toBe("Sign in");
		await click("Sign in");
		await expect.poll(text).toContain("This login no longer works");
		expect(knocks("stage")).toHaveLength(2);
		expect(await saved("Stage")).toEqual([["agency", "old"]]);
		await type("right", "[name=password]");
		await page.waitForTimeout(600);
		await click("Change and sign in");
		await first;
		await expect(heading).toBeVisible();
		await expect.poll(text).toBe("");
		await expect.poll(() => saved("Stage")).toEqual([["agency", "right"]]);
		await expect.poll(words).toContain("Saved in Personal");

		// A new one is saved only after the server has taken it.
		const second = page.goto(at("fresh"));
		await expect.poll(text).toContain("before it shows the page");
		await type("agency", "[name=username]");
		await type("wrong", "[name=password]");
		await page.waitForTimeout(600);
		await click("Sign in");
		await expect.poll(text).toContain("Nothing has been saved");
		expect(await saved("Fresh")).toEqual([]);
		await type("right", "[name=password]");
		await page.waitForTimeout(600);
		await click("Sign in");
		await second;
		await expect(heading).toBeVisible();
		await expect.poll(() => saved("Fresh")).toEqual([["agency", "right"]]);

		// By itself from now on, also for another area of the same server.
		await add("own", "Own", "right");
		const third = page.goto(at("own"));
		await expect.poll(text).toContain("Sign in by itself");
		await helper.evaluate(() => {
			const [view] = chrome.extension.getViews({ type: "popup" });
			const byItself =
				view?.document.querySelector<HTMLElement>("[role=switch]");
			byItself?.focus();
			byItself?.click();
		});
		await page.waitForTimeout(600);
		expect(await focus()).toBe("switch");
		await click("Sign in");
		await third;
		await expect(heading).toBeVisible();
		await expect.poll(text).toBe("");
		await page.goto(at("own", "staff/again"));
		await expect(heading).toBeVisible();
		expect(await text()).toBe("");

		// It lets somebody in and sends them on to another server, which asks as well.
		await add("next", "Next", "right");
		const fourth = page.goto(at("own", "staff/moved?to=next"));
		await expect.poll(text).toContain("next.localhost");
		// Whatever belongs to the first server is over by now.
		await page.waitForTimeout(1_500);
		await click("Sign in");
		await fourth;
		await expect(heading).toBeVisible();
		expect(page.url()).toBe(at("next"));
		await expect.poll(text).toBe("");

		// A picture in another page opens nothing and gets nothing, although there is a login for it.
		await add("late", "Late", "right");
		await page.goto(at("shop", "picture"));
		await expect.poll(() => knocks("late")).toEqual(["late.localhost "]);
		await page.waitForTimeout(1_000);
		expect(await text()).toBe("");
		expect(knocks("late")).toHaveLength(1);

		// While it is locked the browser asks. From the window somebody signs in all the same.
		await helper.evaluate(
			(id) => window.client.lock(id),
			await accountId(helper),
		);
		await expect.poll(() => session(helper)).toBe("locked");
		await page.goto(at("late")).catch(() => {});
		expect(await text()).toBe("");
		expect(knocks("late").every((it) => it.endsWith(" "))).toBe(true);
		await unlock(helper);
		await expect.poll(() => session(helper)).toBe("unlocked");
		await helper.evaluate(() => chrome.action.openPopup());
		await click("Sign in");
		await expect(heading).toBeVisible();
		await expect.poll(text).toBe("");
	});
});

test("somebody finds a vault by name when saving a login", async () => {
	await withWindow(async ({ page, helper }) => {
		await expectItems(helper);
		const name = "Tübingen office, purchasing and deliveries";
		const target = { accountId: await accountId(helper), name };
		await helper.evaluate(async ({ accountId, name }) => {
			for (let at = 0; at < 9; at++)
				await window.client.createVault({
					accountId,
					name: at === 8 ? name : `Office ${at}`,
					icon: "folder",
					vaultType: "personal",
					shortForm: null,
				});
		}, target);
		// Once the last vault has its member, the list of places is ready.
		await expect
			.poll(() =>
				helper.evaluate(({ accountId, name }) => {
					const items = window.client.items(accountId).getSnapshot();
					return (
						items.state === "ready" &&
						items.value.vaults.some(
							(vault) => vault.name === name && vault.members.length > 0,
						)
					);
				}, target),
			)
			.toBe(true);
		const { card, signIn, words, answer } = signingIn(page, helper);
		await signIn("fresh bread", "bakery");
		await expect.poll(words).toContain("Save login?");
		expect(await words()).not.toContain(name);
		const frame = card();
		if (!frame) throw new Error("No card");
		await frame.getByRole("button", { name: /only for you/ }).click();
		const find = frame.getByPlaceholder("Find a vault");
		await find.fill("Tübingen");
		await expect(frame.getByRole("option")).toHaveCount(1);
		await find.press("Enter");
		const chosen = frame.getByRole("button", { name: new RegExp(name) });
		await expect(chosen).toBeVisible();
		expect(
			await chosen.evaluate((button) =>
				[...button.querySelectorAll("span")].every(
					(part) => part.scrollWidth <= part.clientWidth,
				),
			),
		).toBe(true);
		await answer("Save");
		await expect.poll(words).toContain(`Saved in ${name}`);
		expect(
			await frame
				.getByText(`Saved in ${name}`)
				.evaluate((line) => line.scrollWidth <= line.clientWidth),
		).toBe(true);
	});
});

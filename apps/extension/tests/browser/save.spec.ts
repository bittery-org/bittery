/** What goes from a page into Bittery, and servers that ask before they show one. */

import { expect, test } from "@playwright/test";
import {
	accountId,
	addLogin,
	browser,
	clickComes,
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
	// Lower than the question, which is always equally high.
	await page.setViewportSize({ width: 320, height: 200 });
	const { card, words, signIn } = signingIn(page, helper);
	await signIn("another secret");
	await expect.poll(words).toContain("password");
	const box = await (await card()?.frameElement())?.boundingBox();
	expect(box?.x).toBeGreaterThanOrEqual(0);
	expect((box?.x ?? 0) + (box?.width ?? 999)).toBeLessThanOrEqual(320);
	expect((box?.y ?? 0) + (box?.height ?? 999)).toBeLessThanOrEqual(200);
	// What is further down scrolls in the frame, and a click on it counts.
	const later = card()?.getByRole("button", { name: "Not now" });
	await later?.hover();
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

test("the question stands where somebody can answer it, whatever dialog the page opens or closes", async () => {
	const helper = await openWindow();
	const page = await browser.newPage();
	const { words, signIn, answer, saved } = signingIn(page, helper);
	const stands = (where: string) =>
		expect.poll(() => page.locator(`${where} > div`).count()).toBe(1);
	await signIn("a secret", "terrace");
	await expect.poll(words).toContain("Save login?");
	await stands("html");
	await page.evaluate(() => {
		const dialog = document.createElement("dialog");
		dialog.innerHTML = "<h2>Welcome</h2>";
		document.body.append(dialog);
		dialog.showModal();
	});
	await stands("dialog");
	await page.evaluate(() => document.querySelector("dialog")?.close());
	await stands("html");
	await expect.poll(words).toContain("Save login?");
	await page.evaluate(() => document.querySelector("dialog")?.showModal());
	await stands("dialog");
	await expect.poll(words).toContain("Save login?");
	await answer("Save");
	await expect
		.poll(() => saved("Terrace"))
		.toEqual([["mira@example.com", "a secret"]]);
	await page.close();
	await helper.close();
});

test("in large text every button of the question is whole", async () => {
	const helper = await openWindow();
	const page = await browser.newPage();
	await page.setViewportSize({ width: 268, height: 700 });
	const { card, words, signIn } = signingIn(page, helper);
	// A new login has the most buttons.
	await signIn("another secret", "cornflower");
	await expect.poll(words).toContain("Never for this page");
	await card()?.evaluate(() => {
		document.documentElement.style.fontSize = "200%";
	});
	/** Those of which something is missing. */
	const cut = () =>
		card()
			?.locator("button")
			.evaluateAll((buttons) =>
				buttons
					.filter((it) => {
						const { left, right, bottom } = it.getBoundingClientRect();
						return (
							left < 0 ||
							right > innerWidth ||
							bottom > innerHeight ||
							it.scrollWidth > it.clientWidth
						);
					})
					.map((it) => it.textContent),
			);
	await expect.poll(cut).toEqual([]);
	await page.close();
	await helper.close();
});

test("in a window too small to read the question no click answers it", async () => {
	const helper = await openWindow();
	const page = await browser.newPage();
	const { card, words, signIn, saved } = signingIn(page, helper);
	const before = await saved();
	expect(before).toEqual([["mira@example.com", "second secret"]]);
	await page.setViewportSize({ width: 200, height: 200 });
	await signIn("a secret nobody has seen");
	await expect.poll(words).toContain("Change password?");
	const change = card()?.getByRole("button", { name: "Change", exact: true });
	if (!change) throw new Error("no question");
	// The pointer may come with the first one. Everywhere else the second one counts then.
	for (let n = 0; n < 2; n++) {
		await clickComes(change, () => change.click({ force: true }));
		// As long as it may take to save something.
		await page.waitForTimeout(3_000);
	}
	expect(await saved()).toEqual(before);
	expect(await words()).toContain("Change password?");
	await page.close();
	await helper.close();
});

test("only a password that a person has put there leads to a question, and each looks the same", async () => {
	await withWindow(async ({ page, helper }) => {
		const { port } = new URL(website.url);
		const { words } = signingIn(page, helper);
		await addLogin(helper, {
			title: "Herbarium",
			url: `http://herbarium.localhost:${port}`,
			username: "mira",
		});
		/** The page takes its form away once it is sent, and looks how much stands at the edge then. */
		const open = async () => {
			await page.goto(`http://herbarium.localhost:${port}/login`);
			await page.evaluate(() => {
				const form = document.querySelector("form");
				form?.addEventListener("submit", (event) => {
					event.preventDefault();
					form.hidden = true;
				});
				form?.before(
					Object.assign(document.createElement("h2"), { textContent: "Hello" }),
				);
			});
		};
		const height = () =>
			page.evaluate(async () => {
				let most = 0;
				for (const end = performance.now() + 2_500; performance.now() < end; ) {
					for (let y = 16; y < 600; y += 4)
						if (
							document
								.elementsFromPoint(innerWidth - 40, y)
								.some((it) => it.matches("html > div"))
						)
							most = Math.max(most, y);
					await new Promise(requestAnimationFrame);
				}
				return most;
			});
		const type = async (field: string, value: string) => {
			await page.click(`[name=${field}]`);
			await page.keyboard.type(value);
			await page.keyboard.press("Escape");
		};
		const people = {
			new: ["nobody", "some words"],
			changed: ["mira", "some words"],
			known: ["mira", "never-shown"],
		} as const;

		/** The page writes both itself, and sends them with the next click. */
		const written: Record<string, number> = {};
		for (const [name, values] of Object.entries(people)) {
			await open();
			await page.evaluate(
				([user = "", password = ""]) => {
					const form = document.querySelector("form");
					document.querySelector("h2")?.addEventListener("click", () => {
						for (const [name, value] of Object.entries({ user, password })) {
							const field = form?.elements.namedItem(name) as HTMLInputElement;
							field.value = value;
						}
						form?.requestSubmit();
					});
				},
				[...values],
			);
			await page.click("h2");
			written[name] = await height();
		}
		expect(written).toEqual({ new: 0, changed: 0, known: 0 });

		// It puts something else in place of what somebody types.
		await open();
		await page.evaluate(() => {
			const field = document.querySelector<HTMLInputElement>("[name=password]");
			field?.addEventListener("keydown", () => {
				field.value = "some word";
			});
		});
		await type("user", "nobody");
		await type("password", "s");
		await page.click("button");
		expect(await height()).toBe(0);

		const typed: Record<string, number> = {};
		for (const [name, [user, password]] of Object.entries(people)) {
			await open();
			await type("user", user);
			await type("password", password);
			await page.click("button");
			typed[name] = await height();
		}
		expect(typed.new).toBeGreaterThan(0);
		expect(typed).toEqual({ new: typed.new, changed: typed.new, known: 0 });

		// One click or one Enter is one sign-in, whatever the page sends after it.
		for (const isEnter of [false, true]) {
			await open();
			await page.evaluate(() => {
				const form = document.querySelector("form");
				form?.addEventListener(
					"submit",
					() => {
						const field = form.elements.namedItem("user") as HTMLInputElement;
						field.value = "somebody else";
						form.requestSubmit();
					},
					{ once: true },
				);
			});
			await type("user", "nobody");
			await type("password", "some words");
			if (isEnter) await page.keyboard.press("Enter");
			else await page.click("button");
			await expect.poll(words).toContain("nobody");
			expect(await words()).not.toContain("somebody else");
		}
	});
});

test("a login is not lost when the service worker is slow and the page goes on at once", async () => {
	await withWindow(async ({ page, helper }) => {
		await expectItems(helper);
		const { words, answer, signIn } = signingIn(page, helper);
		await signIn("typed before", "hurry", async () => {
			const [worker] = browser.serviceWorkers();
			if (!worker) throw new Error("The service worker is not there.");
			// It answers nobody until the page is long gone.
			void worker.evaluate(() => {
				for (const end = Date.now() + 2_000; Date.now() < end; );
			});
			await page.waitForTimeout(200);
		});
		await expect.poll(words).toContain("Save login?");
		await answer("Not now");
	});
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
		await page.locator("[name=password]").pressSequentially("two");
		await page.keyboard.press("Escape");
		await page.click("button");
		await expect.poll(words).toContain("new.person");
		await answer("Save");
		await expect.poll(words).toContain("Saved in Personal");
		const all = await saved("Segelclub");
		expect([...all].sort()).toEqual([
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
			// More than the card shows at once.
			for (const title of ["Kornblume for two", "Kornblume for three"])
				await window.client.createItem({
					accountId,
					vaultId: items.value.vaults[0]?.vaultId ?? "",
					draft: {
						category: "login",
						data: {
							title,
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
	const all = async () => ({
		Kornblume: await saved("Kornblume"),
		"Kornblume for two": await saved("Kornblume for two"),
		"Kornblume for three": await saved("Kornblume for three"),
	});
	const shared = [["mira@example.com", "shared secret"]];
	await expect.poll(all).toMatchObject({
		"Kornblume for two": shared,
		"Kornblume for three": shared,
	});
	const before = await all();
	await signIn("fourth secret");
	await expect.poll(words).toContain("Which login do you mean?");
	expect(await words()).toContain("kornblume.localhost");
	const change = card()?.getByRole("button", { name: "Change", exact: true });
	expect(await change?.isDisabled()).toBe(true);
	// Somebody has to scroll to the last one, and it stays where it is when they press on it.
	const other = card()?.getByRole("radio").last();
	// The names are the same, so the title says which one it is.
	const title = await other?.evaluate((it) => {
		const words = it.closest("label")?.textContent ?? "";
		return /(Kornblume.*) · /.exec(words)?.[1] ?? "";
	});
	await other?.hover();
	await page.waitForTimeout(800);
	await other?.check();
	// Here it also says who else sees the change. That has to be in sight, wherever somebody has scrolled to.
	const line = card()?.getByRole("status");
	if (!line) throw new Error("no question");
	for (const login of (await card()?.getByRole("radio").all()) ?? []) {
		await login.scrollIntoViewIfNeeded();
		await expect(line).toBeInViewport({ ratio: 1 });
	}
	await answer("Change");
	await expect.poll(all).toEqual({
		...before,
		[title ?? ""]: [["mira@example.com", "fourth secret"]],
	});
	await answer("Undo");
	await expect.poll(all).toEqual(before);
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
		await expect.poll(text).toContain("Sign in automatically");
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
		const before = knocks("late").length;
		await page.goto(at("late")).catch(() => {});
		await expect.poll(() => knocks("late").length).toBeGreaterThan(before);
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
		const place = frame.getByRole("button", { name: /only for you/ });
		await place.hover();
		await page.waitForTimeout(800);
		await place.click();
		const find = frame.getByPlaceholder("Find a vault");
		await find.fill("Tübingen");
		await expect(frame.getByRole("option")).toHaveCount(1);
		await page.waitForTimeout(800);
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
		// It lies there as well, once, and in no other vault.
		await expect
			.poll(() =>
				helper.evaluate((accountId) => {
					const items = window.client.items(accountId).getSnapshot();
					if (items.state !== "ready") return "not loaded";
					const { vaults } = items.value;
					return items.value.items.flatMap(({ data, vaultId }) =>
						data.category === "login" && data.data.title === "Bakery"
							? [vaults.find((vault) => vault.vaultId === vaultId)?.name]
							: [],
					);
				}, target.accountId),
			)
			.toEqual([name]);
		expect(
			await frame
				.getByText(`Saved in ${name}`)
				.evaluate((line) => line.scrollWidth <= line.clientWidth),
		).toBe(true);
	});
});

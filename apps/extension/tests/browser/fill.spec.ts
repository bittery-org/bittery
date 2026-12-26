/** What goes from Bittery into a page: from the window, the list, the keys and the right mouse button. */

import { expect, test } from "@playwright/test";
import {
	accountId,
	addLogin,
	browser,
	clickComes,
	expectItems,
	openWindow,
	PASSWORD,
	pressAway,
	session,
	unlock,
	useExtension,
	website,
	windowUrl,
	withWindow,
} from "./extension";

useExtension({ isSignedIn: true });

test("a login goes from the window only into the page that somebody means", async () => {
	await withWindow(async ({ page, helper, text, click }) => {
		await helper.evaluate(
			async (accountId) => {
				const items = window.client.items(accountId);
				const vaultId = await new Promise<string>((resolve) => {
					const look = () => {
						const shown = items.getSnapshot();
						const vault =
							shown.state === "ready" ? shown.value.vaults[0] : undefined;
						if (vault) resolve(vault.vaultId);
					};
					items.subscribe(look);
					look();
				});
				for (const [title, url, username] of [
					["Leine Bank", "https://leine-bank.example", "4471 0082"],
					["Wolkenkiste", "https://wolkenkiste.example", "lena"],
				] as const)
					await window.client.createItem({
						accountId,
						vaultId,
						draft: {
							category: "login",
							data: {
								title,
								url,
								username,
								password: "never-shown",
								customFields: [],
								tags: [],
							},
						},
					});
			},
			await accountId(helper),
		);
		const port = new URL(website.url).port;
		const openOver = async (host: string, path = "") => {
			await page.goto(`http://${host}:${port}/${path}`);
			await page.bringToFront();
			await helper.evaluate(() => chrome.action.openPopup());
		};
		const close = async () => {
			await helper.evaluate(() =>
				chrome.extension.getViews({ type: "popup" })[0]?.close(),
			);
			await expect.poll(text).toBe("");
		};
		const typed = () =>
			page
				.locator("input")
				.evaluateAll((inputs) =>
					inputs.map((input) => (input as HTMLInputElement).value),
				);

		await openOver("leine-bank.example");
		await expect.poll(text).toContain("4471 0082");
		expect(await text()).not.toContain("never-shown");
		// It was saved with https, and this page has no encryption.
		expect(await text()).toContain("not encrypted");
		// This page has no field.
		expect(await text()).not.toContain("Fill in");
		await close();

		await openOver("leine-bank.example", "login");
		await click("Fill in");
		await expect.poll(typed).toEqual(["4471 0082", "never-shown"]);
		await expect.poll(text).toBe("");

		// The page shows its form only after the window has opened.
		await openOver("leine-bank.example", "late-login");
		await click("Fill in");
		await expect.poll(typed).toEqual(["4471 0082", "never-shown"]);
		await expect.poll(text).toBe("");

		await openOver("leine-bank-service.example", "login");
		await expect.poll(text).toContain("this may be a fake");
		expect(await text()).toContain("leine-bank-service.example");
		expect(await typed()).toEqual(["", ""]);
		await close();

		await openOver("zugvogel.example", "login");
		await expect.poll(text).toContain("Nothing for this page");
		await expect.poll(text).toContain("Last used");
		// Another login only after both addresses were seen.
		await click("Leine Bank");
		await click("Fill in here");
		await expect.poll(text).toContain("Does not belong to this page");
		expect(await typed()).toEqual(["", ""]);
		await click("Fill in anyway");
		await expect.poll(typed).toEqual(["4471 0082", "never-shown"]);
		await click("Add");
		await expect.poll(text).toBe("");

		await openOver("zugvogel.example", "login");
		await click("Fill in");
		await expect.poll(typed).toEqual(["4471 0082", "never-shown"]);
		await expect.poll(text).toBe("");
	});
});

test("another service of the same computer at home gets a login only after a question", async () => {
	await withWindow(async ({ page, helper, text, click }) => {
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
							title: "Photos at home",
							url,
							username: "at-home",
							password: "never-shown",
							customFields: [],
							tags: [],
						},
					},
				});
			},
			{ accountId: await accountId(helper), url: "http://nas.home:5000" },
		);
		const typed = () => page.locator("[name=user]").inputValue();
		await page.goto(`http://nas.home:${port}/login`);
		await page.bringToFront();
		await helper.evaluate(() => chrome.action.openPopup());
		await expect.poll(text).toContain("another service on this device");
		expect(await text()).toContain("nas.home:5000");
		await click("Photos at home");
		await click("Fill in here");
		await expect.poll(text).toContain("Does not belong to this page");
		// Without the ports both lines would say the same.
		expect(await text()).toContain("nas.home:5000");
		expect(await text()).toContain(`nas.home:${port}`);
		expect(await typed()).toBe("");
		await click("Fill in anyway");
		await expect.poll(typed).toBe("at-home");
		await helper.evaluate(() =>
			chrome.extension.getViews({ type: "popup" })[0]?.close(),
		);
	});
});

test("somebody shows the fields once, and then it works by itself in this page", async () => {
	await withWindow(async ({ page, helper, text, click }) => {
		const host = `leine-bank.example:${new URL(website.url).port}`;
		const openOver = async (path: string) => {
			await page.goto(`http://${host}/${path}`);
			await page.bringToFront();
			await helper.evaluate(() => chrome.action.openPopup());
		};
		const typed = () =>
			page
				.locator("input")
				.evaluateAll((inputs) =>
					inputs.map((input) => (input as HTMLInputElement).value),
				);
		const said = async () => {
			const frame = page.frames().find((it) => it.url().includes("list.html"));
			// It can close while somebody reads it.
			const text = frame?.locator("body").textContent();
			return (await text?.catch(() => "")) ?? "";
		};

		// Whoever changes their mind has given nothing away.
		await openOver("unclear");
		await expect.poll(text).toContain("cannot find the fields");
		await click("Show the fields");
		await expect.poll(text).toBe("");
		await expect.poll(said).toContain("the username");
		await page.keyboard.press("Escape");
		await expect.poll(said).toBe("");
		await page.click("[name=one]");
		await page.click("[name=two]");
		expect(await typed()).toEqual(["", ""]);

		await openOver("unclear");
		await click("Show the fields");
		await expect.poll(said).toContain("the username");
		// Enter means the field too, and does not send the form.
		const address = page.url();
		await page.focus("[name=one]");
		await page.keyboard.press("Enter");
		await expect.poll(said).toContain("the password");
		expect(await typed()).toEqual(["", ""]);
		expect(page.url()).toBe(address);
		await page.click("[name=two]");
		await expect.poll(typed).toEqual(["4471 0082", "never-shown"]);
		await expect.poll(said).toContain(`in this browser for ${host}`);
		await expect.poll(said).toBe("");

		await openOver("unclear");
		await click("Fill in");
		await expect.poll(typed).toEqual(["4471 0082", "never-shown"]);
		await expect.poll(text).toBe("");

		// The profile of the browser does not say where somebody has a login.
		const kept = await helper.evaluate(() => JSON.stringify(localStorage));
		expect(kept).not.toContain("unclear");

		await openOver("unclear?changed");
		await expect.poll(text).toContain("looks different than last time");
		expect(await typed()).toEqual(["", "", ""]);
		await helper.evaluate(() =>
			chrome.extension.getViews({ type: "popup" })[0]?.close(),
		);
	});
});

test("the list at a field fills in what a person has seen and clicked", async () => {
	const page = await browser.newPage();
	const { port } = new URL(website.url);
	const list = async () => {
		const find = () =>
			page.frames().find((it) => it.url().endsWith("/list.html"));
		await expect.poll(() => find() !== undefined).toBe(true);
		const frame = find();
		if (!frame) throw new Error("no list");
		return frame;
	};
	const typed = () =>
		page
			.locator("input")
			.evaluateAll((inputs) =>
				inputs.map((input) => (input as HTMLInputElement).value),
			);
	const login = `http://leine-bank.example:${port}/login`;
	await page.goto(login);
	await page.click("[name=user]");
	const row = (await list()).getByRole("menuitem");
	await expect(row).toContainText("4471 0082");
	await expect((await list()).locator("body")).not.toContainText("never-shown");
	// The list was not there long enough, and the pointer jumped onto it.
	await row.click();
	await expect(row).not.toContainText("Not encrypted");
	await page.waitForTimeout(800);
	await row.click();
	// It was saved with https, and this page has no encryption.
	await expect(row).toContainText("Not encrypted");
	expect(await typed()).toEqual(["", ""]);
	await page.waitForTimeout(800);
	await row.click();
	await expect.poll(typed).toEqual(["4471 0082", "never-shown"]);
	await expect.poll(() => page.frames().length).toBe(1);
	// The sign in the field says so, until the website empties the field. Only the browser can look into it.
	const devtools = await browser.newCDPSession(page);
	const hasCheck = async () => {
		const all = { depth: -1, pierce: true };
		const { root } = await devtools.send("DOM.getDocument", all);
		return JSON.stringify(root).includes("M20 6 9 17l-5-5");
	};
	await expect.poll(hasCheck).toBe(true);
	await page.locator("[name=password]").evaluate((it) => {
		(it as HTMLInputElement).value = "";
		it.dispatchEvent(new Event("input", { bubbles: true }));
	});
	await expect.poll(hasCheck).toBe(false);

	// The website puts a picture of its own on top, and lets the click through.
	await page.goto(`http://workshop.localhost:${port}/login`);
	await page.goto(login);
	await page.click("[name=user]");
	const below = (await list()).getByRole("menuitem");
	await expect(below).toBeVisible();
	await page.evaluate(() => {
		const picture = document.createElement("div");
		picture.popover = "manual";
		picture.textContent = "You have won";
		picture.style.cssText =
			"inset:0;width:100vw;height:100vh;border:0;background:#fff;pointer-events:none";
		document.body.append(picture);
		picture.showPopover();
	});
	await below.hover();
	await page.waitForTimeout(800);
	for (let n = 0; n < 3; n++) await below.click();
	expect(await below.textContent()).not.toContain("Not encrypted");
	expect(await typed()).toEqual(["", ""]);

	// Whoever writes at once does not want it, also when it is on its way.
	await page.goto(login);
	await page.click("[name=user]");
	await page.keyboard.type("mira");
	await page.waitForTimeout(1_000);
	expect(page.frames().length).toBe(1);
	await page.click("[name=password]");
	await expect((await list()).getByRole("menuitem")).toBeVisible();

	// With the keys: from the field into the list, back, and again.
	await page.goto(login);
	await page.click("[name=user]");
	const keyed = (await list()).getByRole("menuitem");
	await expect(keyed).toBeVisible();
	await page.keyboard.press("ArrowDown");
	await expect(keyed).toBeFocused();
	// More than once, because nothing of the list may stay behind.
	for (let n = 0; n < 5; n++) {
		await pressAway(page, "Escape");
		await expect.poll(() => page.frames().length).toBe(1);
		await expect(page.locator("[name=user]")).toBeFocused();
		await page.keyboard.press("ArrowDown");
		const back = (await list()).getByRole("menuitem");
		await expect(back).toBeVisible();
		await page.keyboard.press("ArrowDown");
		await expect(back).toBeFocused();
	}
	await pressAway(page, "Escape");
	await expect.poll(() => page.frames().length).toBe(1);
	await page.keyboard.press("ArrowDown");
	const again = (await list()).getByRole("menuitem");
	await expect(again).toBeVisible();
	await page.waitForTimeout(800);
	await page.keyboard.press("ArrowDown");
	await page.waitForTimeout(300);
	await page.keyboard.press("Enter");
	await expect(again).toContainText("Not encrypted");
	await page.waitForTimeout(800);
	await pressAway(page, "Enter");
	await expect.poll(typed).toEqual(["4471 0082", "never-shown"]);

	// The website puts the same page into a frame of its own.
	await page.goto(login);
	const url = new URL("/list.html", windowUrl).href;
	await page.evaluate((url) => {
		const frame = document.createElement("iframe");
		frame.onload = () => frame.contentWindow?.postMessage("guess", "*");
		frame.src = url;
		document.body.append(frame);
	}, url);
	await page.waitForTimeout(500);
	// Its address outside is another one, so the browser does not even open it.
	expect(page.frames().map((it) => it.url())).not.toContain(url);
	await page.close();
});

/** Opens the list at a field of a page without encryption. The first click on it that counts says so. */
async function openRow(ownZoom = "") {
	const page = await browser.newPage();
	const { port } = new URL(website.url);
	await page.goto(`http://leine-bank.example:${port}/login`);
	await page.evaluate((zoom) => {
		document.documentElement.style.zoom = zoom;
	}, ownZoom);
	await page.focus("[name=user]");
	const find = () =>
		page.frames().find((it) => it.url().endsWith("/list.html"));
	await expect.poll(() => find() !== undefined).toBe(true);
	const row = find()?.getByRole("menuitem");
	if (!row) throw new Error("no list");
	await expect(row).toContainText("4471 0082");
	return {
		page,
		row,
		/** Goes to the row and clicks it after a while, whether that counts or not. */
		click: async (after: number, size = 1) => {
			const field = await page.locator("[name=user]").evaluate((it) => {
				const { left, bottom } = it.getBoundingClientRect();
				return { left, bottom };
			});
			// In the middle of the row, below the field and a small gap.
			const at = [
				(field.left + 100) * size,
				(field.bottom + 34) * size,
			] as const;
			// Right after a zoom the browser may still take a movement to where the list was before.
			await expect
				.poll(async () => {
					await page.mouse.move(0, 0);
					await page.mouse.move(...at);
					return row.evaluate((it) => it.matches(":hover"));
				})
				.toBe(true);
			await page.waitForTimeout(after);
			await clickComes(row, () => page.mouse.click(...at));
		},
		/** What the page does to the element of Bittery that it can see. */
		style: (styles: Record<string, string>) =>
			page.evaluate((styles) => {
				const host = document.querySelector<HTMLElement>("html > div");
				for (const [name, value] of Object.entries(styles))
					host?.style.setProperty(name, value);
			}, styles),
	};
}

test("the list and its warning each want a press of their own", async () => {
	// Again, should the computer once take half a second between the two clicks.
	await expect(async () => {
		const { page, row } = await openRow();
		await row.hover();
		await page.waitForTimeout(800);
		await row.dblclick();
		await page.waitForTimeout(300);
		const value = await page.inputValue("[name=user]");
		await page.close();
		expect(value).toBe("");
	}).toPass({ timeout: 30_000 });

	const { page } = await openRow();
	const user = page.locator("[name=user]");
	// The key is down before there is a list.
	await page.reload();
	await page.evaluate(() => {
		const go = (event: Event) => {
			event.preventDefault();
			document.querySelector<HTMLElement>("[name=user]")?.focus();
		};
		addEventListener("keydown", go, { once: true });
	});
	await page.keyboard.down("Enter");
	const list = () =>
		page.frames().find((it) => it.url().endsWith("/list.html"));
	await expect.poll(() => list()?.getByRole("menuitem").count()).toBe(1);
	await page.waitForTimeout(800);
	for (let n = 0; n < 3; n++) await page.keyboard.down("Enter");
	await page.waitForTimeout(300);
	expect(await list()?.locator("body").textContent()).not.toContain(
		"Not encrypted",
	);
	await expect(user).toHaveValue("");
	await page.close();
});

test("the list comes back when a person takes a letter away, and not when the page does", async () => {
	const { page } = await openRow();
	await page.keyboard.type("x");
	await expect.poll(() => page.frames().length).toBe(1);
	await page.evaluate(() => {
		const field = document.querySelector<HTMLInputElement>("[name=user]");
		if (field) field.value = "";
	});
	await page.keyboard.type("4");
	await page.waitForTimeout(1_000);
	expect(page.frames()).toHaveLength(1);
	await page.keyboard.press("Backspace");
	await expect.poll(() => page.frames().length).toBe(2);
	await page.close();
});

test("in a modal dialog the list stands where somebody can press it", async () => {
	const { page } = await openRow();
	await page.reload();
	await page.evaluate(() => {
		const dialog = document.createElement("dialog");
		dialog.append(...document.querySelectorAll("form"));
		document.body.append(dialog);
		dialog.showModal();
	});
	await page.click("[name=user]");
	const row = () =>
		page
			.frames()
			.find((it) => it.url().endsWith("/list.html"))
			?.getByRole("menuitem");
	await expect.poll(() => row()?.count()).toBe(1);
	await row()?.hover();
	await page.waitForTimeout(800);
	await row()?.click();
	await expect(row() ?? page.locator("body")).toContainText("Not encrypted");
	await page.close();
});

// How long it has to stand there is in `use-seen.test.tsx`, where the test has the clock.
test("a click in the list counts only where the list has its own size", async () => {
	const { page, row, click, style } = await openRow();
	for (const size of [0.2, 1.5]) {
		await style({ zoom: `${size}` });
		await click(1_000, size);
		await expect(row).not.toContainText("Not encrypted");
	}
	await style({ zoom: "1" });
	await click(2_000);
	await expect(row).toContainText("Not encrypted");
	await page.close();
});

test("whatever a page does to the element of the list, the list stands where it was and can be read", async () => {
	const { page, row, click, style } = await openRow();
	await style({
		opacity: "0.05",
		display: "block",
		height: "200px",
		transform: "translateX(300px)",
		"mask-image": "linear-gradient(#000 10%, transparent 10%)",
	});
	// A click at its place only counts while the browser says that nothing covers, fades or moves it. With
	// another `display` it says so once something in the list is drawn again, and the first click does that at
	// the latest.
	await expect(async () => {
		await click(800);
		await expect(row).toContainText("Not encrypted", { timeout: 1_000 });
	}).toPass({ timeout: 10_000 });
	await page.close();
});

test("the list is there for whoever zooms, and on a page with a zoom of its own", async () => {
	const own = await openRow("0.8");
	await own.click(800);
	await expect(own.row).toContainText("Not encrypted");
	await own.page.close();

	const { page, row, click } = await openRow();
	const zoom = (factor: number) =>
		browser.serviceWorkers()[0]?.evaluate(async (factor) => {
			const [tab] = await chrome.tabs.query({
				active: true,
				lastFocusedWindow: true,
			});
			await chrome.tabs.setZoom(tab?.id ?? 0, factor);
		}, factor);
	await zoom(1.5);
	await expect.poll(() => page.evaluate(() => devicePixelRatio)).toBe(1.5);
	await click(800);
	await expect(row).toContainText("Not encrypted");
	// The browser keeps it for this website.
	await zoom(1);
	await page.close();
});

test("the list is as light or dark as the page around the field, and else as Bittery is", async () => {
	const { page } = await openRow();
	// The setting of Bittery follows the system.
	await page.emulateMedia({ colorScheme: "dark" });
	const looks = async (style: string) => {
		await page.reload();
		await page.evaluate((style) => {
			document.body.style.cssText = style;
		}, style);
		await page.click("[name=user]");
		const list = () =>
			page.frames().find((it) => it.url().endsWith("/list.html"));
		await expect.poll(() => list()?.getByRole("menuitem").count()).toBe(1);
		return list()?.evaluate(() => {
			const isDark = document.documentElement.classList.contains("dark");
			// The browser would paint a ground of its own behind the round corners.
			const root = getComputedStyle(document.documentElement).colorScheme;
			return [isDark ? "dark" : "light", root];
		});
	};
	expect(await looks("background:#fff")).toEqual(["light", "normal"]);
	// A page that turns dark afterwards changes nothing, and what stands there keeps a ground of its own.
	expect(
		await page.evaluate(async () => {
			document.body.style.background = "#000";
			await new Promise(requestAnimationFrame);
			return getComputedStyle(document.body).backgroundColor;
		}),
	).toBe("rgb(0, 0, 0)");
	const list = page.frames().find((it) => it.url().endsWith("/list.html"));
	expect(
		await list?.evaluate(() => {
			const ground = document.querySelector("#root > div");
			const isDark = document.documentElement.classList.contains("dark");
			return [isDark, ground && getComputedStyle(ground).backgroundColor];
		}),
	).toEqual([false, "oklch(1 0 0)"]);
	expect(await looks("background:oklch(0.2 0.02 285)")).toEqual([
		"dark",
		"normal",
	]);
	// The page says nothing, and the browser paints it white.
	expect(await looks("")).toEqual(["light", "normal"]);
	const picture = "background:linear-gradient(#fff,#eee)";
	expect(await looks(picture)).toEqual(["dark", "normal"]);
	await page.emulateMedia({ colorScheme: "light" });
	expect(await looks(picture)).toEqual(["light", "normal"]);
	await page.close();
});

test("where no login belongs to the page, a field shows nothing, and the sign of Bittery has the hint", async () => {
	await withWindow(async ({ page, helper, text }) => {
		const { port } = new URL(website.url);
		for (const [title, url] of [
			["Segelclub", "https://segelclub.example"],
			["Printer", "http://printer.home:5000"],
		] as const)
			await addLogin(helper, { title, url, username: "mira" });
		const visit = (host: string) => page.goto(`http://${host}:${port}/login`);
		/**
		 * With one click anywhere the page brings a field of its own, and looks how much stands below it. Says
		 * every height that it has seen, also one that was there for a moment.
		 */
		const heightsAt = async (host: string) => {
			await visit(host);
			await page.evaluate(() => {
				document.body.innerHTML = "<h1>Welcome</h1>";
				const field = document.createElement("input");
				field.autocomplete = "username";
				field.style.cssText = "width:3px;height:3px;padding:0;border:0";
				addEventListener("click", () => {
					document.body.append(field);
					field.focus();
				});
			});
			await page.click("h1");
			return page.evaluate(async () => {
				const { left = 0, bottom = 0 } =
					document.querySelector("input")?.getBoundingClientRect() ?? {};
				const seen = new Set<number>();
				for (const end = performance.now() + 1_500; performance.now() < end; ) {
					let most = 0;
					// The sign in the field is there for everybody.
					for (let below = 20; below < 340; below += 4)
						if (
							document
								.elementsFromPoint(left + 20, bottom + below)
								.some((it) => it.matches("html > div"))
						)
							most = below;
					if (most > 0) seen.add(most);
					await new Promise(requestAnimationFrame);
				}
				return [...seen];
			});
		};
		const badge = () =>
			browser.serviceWorkers()[0]?.evaluate(async () => {
				const [tab] = await chrome.tabs.query({
					active: true,
					lastFocusedWindow: true,
				});
				return chrome.action.getBadgeText({ tabId: tab?.id });
			});
		const own = "segelclub.example";
		const none = "radrunde.quiz.example";
		const others = [
			// It may be a fake, has the same name, or is another service of the same computer.
			"segelclub-login.example",
			"segelclub.quiz.example",
			"printer.home",
		];
		await page.bringToFront();
		const heights: Record<string, number[]> = {};
		const badges: Record<string, string | undefined> = {};
		for (const host of [own, none, ...others]) {
			heights[host] = await heightsAt(host);
			badges[host] = await badge();
		}
		expect(heights[own]).toHaveLength(1);
		const each = (hosts: string[], value: unknown) =>
			Object.fromEntries(hosts.map((host) => [host, value]));
		expect(heights).toMatchObject(each([none, ...others], []));
		expect(badges).toEqual({ ...each([own, none], ""), ...each(others, "!") });

		// With the keys the window opens at once, and has both addresses.
		await visit("segelclub-login.example");
		await browser.serviceWorkers()[0]?.evaluate(async () => {
			const [tab] = await chrome.tabs.query({
				active: true,
				lastFocusedWindow: true,
			});
			const { onCommand } = chrome.commands as unknown as {
				onCommand: { dispatch(...what: unknown[]): void };
			};
			onCommand.dispatch("fill-in", tab);
		});
		await expect.poll(text).toContain("this may be a fake");
		expect(page.frames()).toHaveLength(1);
		await helper.evaluate(() =>
			chrome.extension.getViews({ type: "popup" })[0]?.close(),
		);

		// While it is locked, every page sees the same.
		await helper.evaluate(
			(id) => window.client.lock(id),
			await accountId(helper),
		);
		await expect.poll(() => session(helper)).toBe("locked");
		await page.bringToFront();
		for (const host of [own, none, ...others])
			heights[host] = await heightsAt(host);
		expect(heights[own]).toHaveLength(1);
		expect(heights).toEqual(each([own, none, ...others], heights[own]));
		await page.goto("about:blank");
		await unlock(helper);
	});
});

test("a login of another address says so, and Enter in the field does not take it", async () => {
	await withWindow(async ({ page, helper }) => {
		const { port } = new URL(website.url);
		await addLogin(helper, {
			title: "Office",
			url: "http://intern.agentur.example",
			username: "mira",
		});
		await page.goto(`http://blog.agentur.example:${port}/login`);
		await page.click("[name=user]");
		const row = () =>
			page
				.frames()
				.find((it) => it.url().endsWith("/list.html"))
				?.getByRole("menuitem");
		await expect
			.poll(async () => (await row()?.textContent()) ?? "")
			.toContain("mira");
		expect(await row()?.textContent()).toContain("intern.agentur.example");
		await page.waitForTimeout(800);
		// It is the Enter of the page, which sends its empty form.
		await page.keyboard.press("Enter");
		await page.waitForURL("**/session?user=&password=");

		await page.goBack();
		await page.click("[name=user]");
		await expect.poll(() => row() !== undefined).toBe(true);
		await row()?.hover();
		await page.waitForTimeout(800);
		await row()?.click();
		await expect(page.locator("[name=user]")).toHaveValue("mira");
	});
});

test("the keys and the right mouse button fill in, and whatever is unclear is asked first", async () => {
	await withWindow(async ({ page, helper, text }) => {
		const { port } = new URL(website.url);
		const at = (host: string, path: string) =>
			page.goto(`http://${host}:${port}/${path}`);
		await expectItems(helper);
		const add = async (username: string) =>
			helper.evaluate(
				async ({ accountId, url, username }) => {
					const items = window.client.items(accountId).getSnapshot();
					if (items.state !== "ready") throw new Error("nothing is here");
					await window.client.createItem({
						accountId,
						vaultId: items.value.vaults[0]?.vaultId ?? "",
						draft: {
							category: "login",
							data: {
								title: `Boat club ${username}`,
								url,
								username,
								password: "never-shown",
								customFields: [],
								tags: [],
							},
						},
					});
				},
				{
					accountId: await accountId(helper),
					url: `http://boat.localhost:${port}`,
					username,
				},
			);
		// What the browser says when somebody presses the keys or chooses in its menu.
		const say = async (menuItemId?: string) => {
			const [worker] = browser.serviceWorkers();
			await page.bringToFront();
			await worker?.evaluate(async (menuItemId) => {
				const [tab] = await chrome.tabs.query({
					active: true,
					lastFocusedWindow: true,
				});
				type Said = { dispatch(...what: unknown[]): void };
				const { commands, contextMenus } = chrome;
				if (menuItemId === undefined)
					(commands.onCommand as unknown as Said).dispatch("fill-in", tab);
				else
					(contextMenus.onClicked as unknown as Said).dispatch(
						{ menuItemId, frameId: 0 },
						tab,
					);
			}, menuItemId);
		};
		const typed = () =>
			page
				.locator("input")
				.evaluateAll((inputs) =>
					inputs.map((input) => (input as HTMLInputElement).value),
				);
		const said = async () => {
			const frame = page.frames().find((it) => it.url().includes("list.html"));
			const words = frame?.locator("body").textContent();
			return (await words?.catch(() => "")) ?? "";
		};
		const frameOf = () =>
			page.frames().find((it) => it.url().includes("list.html"));
		const menuAt = (field: string) => page.click(field, { button: "right" });

		await add("mira");
		await at("boat.localhost", "login");
		await say();
		await expect.poll(typed).toEqual(["mira", "never-shown"]);

		// Nobody can read there what a field is for. Somebody says it with the menu.
		await at("boat.localhost", "unclear");
		await menuAt("[name=two]");
		await say("password");
		await expect.poll(typed).toEqual(["", "never-shown"]);
		await menuAt("[name=one]");
		await say("newPassword");
		await expect.poll(said).toContain("16 characters");
		expect(await typed()).toEqual(["", "never-shown"]);

		// The form where the list stands gets it, with the mouse and with the keys.
		for (const withKeys of [false, true]) {
			await at("boat.localhost", "two");
			await page.click("[name=client]");
			await expect.poll(said).toContain("mira");
			await page.waitForTimeout(800);
			if (withKeys) {
				await page.keyboard.press("ArrowDown");
				await page.waitForTimeout(300);
				await pressAway(page, "Enter");
			} else {
				const list = page.frames().find((it) => it.url().includes("list.html"));
				await list?.getByRole("menuitem").hover();
				await page.waitForTimeout(300);
				await list?.getByRole("menuitem").click();
			}
			await expect.poll(typed).toEqual(["", "", "mira", "never-shown"]);
		}

		// For a single value with two logins somebody says whose it is.
		await add("karla");
		await at("boat.localhost", "login");
		await menuAt("[name=user]");
		await say("userName");
		await expect.poll(said).toContain("karla");
		expect(await typed()).toEqual(["", ""]);
		const frame = page.frames().find((it) => it.url().includes("list.html"));
		const row = frame?.getByRole("menuitem").filter({ hasText: "karla" });
		await row?.hover();
		await page.waitForTimeout(800);
		await row?.click();
		await expect.poll(typed).toEqual(["karla", ""]);

		// Whoever writes finds it, and Enter is theirs again. In an empty field it takes the first one.
		const rows = () => frameOf()?.getByRole("menuitem");
		await at("boat.localhost", "login");
		await page.click("[name=user]");
		await expect.poll(() => rows()?.count()).toBe(2);
		await page.keyboard.type("mir");
		await expect.poll(() => rows()?.count()).toBe(1);
		await expect.poll(said).toContain("mira");
		await page.keyboard.type("x");
		await expect.poll(said).toBe("");
		await page.keyboard.press("Backspace");
		await expect.poll(said).toContain("mira");
		expect(await typed()).toEqual(["mir", ""]);
		await at("boat.localhost", "login");
		await page.click("[name=user]");
		await expect.poll(() => rows()?.count()).toBe(2);
		// Too early is no choice, and the form does not go anywhere.
		await page.keyboard.press("Enter");
		expect(await typed()).toEqual(["", ""]);
		await page.waitForTimeout(800);
		await page.keyboard.press("Enter");
		await expect.poll(typed).toEqual(["karla", "never-shown"]);

		// This page has no encryption, and the login was saved with it.
		await at("leine-bank.example", "login");
		await say();
		await expect.poll(said).toContain("4471 0082");
		expect(await typed()).toEqual(["", ""]);

		// There is nothing for this page. The window opens.
		await at("nobody.localhost", "login");
		await say();
		await expect.poll(text).not.toBe("");
		expect(await typed()).toEqual(["", ""]);
		await helper.evaluate(() =>
			chrome.extension.getViews({ type: "popup" })[0]?.close(),
		);
	});
});

test("only what a person types finds something in the list, and only a login", async () => {
	await withWindow(async ({ page, helper }) => {
		const { port } = new URL(website.url);
		const own = `http://rowing.localhost:${port}`;
		await expectItems(helper);
		await helper.evaluate(
			async ({ accountId, url }) => {
				const items = window.client.items(accountId).getSnapshot();
				if (items.state !== "ready") throw new Error("nothing is here");
				const [vault] = items.value.vaults;
				const place = { accountId, vaultId: vault?.vaultId ?? "" };
				const none = { customFields: [], tags: [] };
				const login = { title: "Rowing", url, username: "mira", ...none };
				const street = "Uferweg 3";
				const home = {
					id: "1",
					street,
					city: "",
					state: "",
					zip: "",
					country: "",
				};
				const person = {
					title: "At home",
					addresses: [home],
					phoneNumbers: [],
				};
				await window.client.createItem({
					...place,
					draft: {
						category: "login",
						data: { ...login, password: "never-shown" },
					},
				});
				await window.client.createItem({
					...place,
					draft: { category: "identity", data: { ...person, ...none } },
				});
			},
			{ accountId: await accountId(helper), url: own },
		);
		const list = () =>
			page.frames().find((it) => it.url().includes("list.html"));
		const isThere = (text: string) =>
			expect
				.poll(async () => (await list()?.locator("body").textContent()) ?? "")
				.toContain(text);
		const isGone = () => expect.poll(() => page.frames().length).toBe(1);
		const openAt = async (path: string, field: string, text: string) => {
			await page.goto(`${own}/${path}`);
			await page.click(`[name=${field}]`);
			await isThere(text);
		};
		const openLogin = () => openAt("login", "user", "mira");
		/** The page writes into its field, and looks whether anything of Bittery stands below it then. */
		const write = (name: string, text: string) =>
			page.evaluate(
				async ([name = "", text = ""]) => {
					const field = document.querySelector<HTMLInputElement>(
						`[name=${name}]`,
					);
					if (!field) throw new Error("no field");
					field.select();
					document.execCommand("insertText", false, text);
					await new Promise((resolve) => setTimeout(resolve, 700));
					const { left, bottom } = field.getBoundingClientRect();
					return document
						.elementsFromPoint(left + 20, bottom + 25)
						.some((it) => it.matches("html > div"));
				},
				[name, text],
			);
		const seen: Record<string, boolean> = {};
		for (const guess of ["mir", "rowing", "personal", "nobody"]) {
			await openLogin();
			seen[guess] = await write("user", guess);
		}
		for (const guess of ["ufer", "nowhere"]) {
			await openAt("checkout", "street", "Uferweg 3");
			seen[guess] = await write("street", guess);
		}
		expect(Object.values(seen)).toEqual(Array(6).fill(false));

		// The page puts something before the letter that somebody types, or after it.
		for (const type of ["keydown", "keyup"]) {
			await openLogin();
			await page.evaluate((type) => {
				const field = document.querySelector<HTMLInputElement>("[name=user]");
				field?.addEventListener(type, () => {
					if (type === "keydown") field.value = "mi";
					else document.execCommand("insertText", false, "ira");
				});
			}, type);
			await page.keyboard.press(type === "keydown" ? "r" : "m");
			await isGone();
		}
		// Whatever comes in one piece is no typing either.
		await openLogin();
		await page.keyboard.insertText("mira");
		await isGone();

		await openLogin();
		await page.keyboard.type("mix");
		await isGone();
		await page.keyboard.press("Backspace");
		await isThere("mira");
		await page.keyboard.type("r");
		await isThere("mira");
		await page.keyboard.press("ControlOrMeta+a");
		await page.keyboard.type("m");
		await isThere("mira");
		await page.keyboard.press("Backspace");
		await isThere("mira");
	});
});

test("a login gets its one-time codes from the QR code of the page", async () => {
	await withWindow(async ({ page, helper, text, click }) => {
		const { port } = new URL(website.url);
		const own = `http://cloud.localhost:${port}`;
		await expectItems(helper);
		await helper.evaluate(
			async ({ accountId, url }) => {
				const items = window.client.items(accountId).getSnapshot();
				if (items.state !== "ready") throw new Error("nothing is here");
				for (const [title, username] of [
					["Cloud work", "karla@example.com"],
					["Cloud", "mira@example.com"],
				] as const)
					await window.client.createItem({
						accountId,
						vaultId: items.value.vaults[0]?.vaultId ?? "",
						draft: {
							category: "login",
							data: {
								title,
								url,
								username,
								password: "never-shown",
								customFields: [],
								tags: [],
							},
						},
					});
			},
			{ accountId: await accountId(helper), url: own },
		);
		const list = () =>
			page.frames().find((it) => it.url().endsWith("/list.html"));
		const words = async () =>
			(await list()
				?.locator("body")
				.innerText()
				.catch(() => "")) ?? "";
		const press = async (name: string) => {
			const button = list()?.locator("button", { hasText: name });
			await button?.hover();
			await page.waitForTimeout(800);
			await button?.click();
		};
		const code = page.locator("[name=code]");
		const setUp = "Set up one-time codes";

		await page.goto(`${own}/security/without`);
		await code.click();
		await expect.poll(words).toContain(setUp);
		await press(setUp);
		await expect.poll(words).toContain("no QR code");

		await page.goto(`${own}/security`);
		await code.click();
		await expect.poll(words).toContain(setUp);
		await press(setUp);
		await expect.poll(words).toContain("Goes to");
		// The page says whose code it is, and nothing is saved yet.
		await expect(
			list()?.getByRole("radio", { name: "mira@example.com" }) ?? code,
		).toBeChecked();
		await expect(code).toHaveValue("");
		await press("Set up");
		await expect(code).toHaveValue(/^\d{6}$/);
		await expect.poll(list).toBeUndefined();
		const withCodes = await helper.evaluate(
			(accountId) => {
				const items = window.client.items(accountId).getSnapshot();
				if (items.state !== "ready") return [];
				return items.value.items.flatMap(({ data, hasTotp }) =>
					hasTotp && data.category === "login" && data.data.title === "Cloud"
						? [data.data.username]
						: [],
				);
			},
			await accountId(helper),
		);
		expect(withCodes).toEqual(["mira@example.com"]);

		// From now on it is there like anywhere else.
		await page.goto(`${own}/security`);
		await code.click();
		await expect.poll(words).toContain("mira@example.com");
		expect(await words()).not.toContain(setUp);

		await page.keyboard.press("Escape");
		await helper.evaluate(() => chrome.action.openPopup());
		await click("Cloud");
		await expect.poll(text).toContain("Fill in");
		await click("Cloud work");
		await expect.poll(text).not.toContain("Fill in");
		await click("New");
		await expect.poll(text).toContain("New login");
		expect(await text()).not.toContain("Save and fill in");
		await helper.evaluate(() =>
			chrome.extension.getViews({ type: "popup" })[0]?.close(),
		);
	});
});

test("one choice is enough for a sign-in over three pages, and only there", async () => {
	const { port } = new URL(website.url);
	const own = `http://steps.localhost:${port}`;
	const helper = await openWindow();
	await expect.poll(() => session(helper)).toBe("unlocked");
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
						title: "Three steps",
						url,
						username: "mira",
						password: "second page",
						totpSecret: "GEZDGNBVGY3TQOJQGEZDGNBVGY3TQOJQ",
						customFields: [],
						tags: [],
					},
				},
			});
		},
		{ accountId: await accountId(helper), url: own },
	);
	const page = await browser.newPage();
	const choose = async () => {
		await page.goto(`${own}/steps/name`);
		await page.click("[name=user]");
		const find = () =>
			page.frames().find((it) => it.url().endsWith("/list.html"));
		await expect.poll(() => find() !== undefined).toBe(true);
		const row = find()?.getByRole("menuitem");
		if (!row) throw new Error("no list");
		await row.hover();
		await page.waitForTimeout(800);
		await row.click();
		await expect(page.locator("[name=user]")).toHaveValue("mira");
	};
	const password = page.locator("[name=password]");

	await choose();
	await page.click("button");
	await expect(password).toHaveValue("second page");
	await page.click("button");
	await expect(page.locator("[name=code]")).toHaveValue(/^\d{6}$/);

	// The page says that somebody else signs in.
	await choose();
	await page.goto(`${own}/steps/password?user=karla`);
	await page.waitForTimeout(1_500);
	await expect(password).toHaveValue("");

	// Another website came in between.
	await choose();
	await page.goto(`http://stranger.localhost:${port}/steps/password`);
	await page.waitForTimeout(1_500);
	await expect(password).toHaveValue("");
	await page.goto(`${own}/steps/password`);
	await page.waitForTimeout(1_500);
	await expect(password).toHaveValue("");

	// An embedded page is not the page.
	await choose();
	await page.goto(`${own}/steps/embedded`);
	await page.waitForTimeout(1_500);
	const embedded = page.frameLocator("iframe").locator("[name=password]");
	await expect(embedded).toHaveValue("");
	await page.close();
	await helper.close();
});

test("a locked list leads to the window, and has the logins afterwards", async () => {
	await withWindow(async ({ page, helper, visit, text, click, type }) => {
		await addLogin(helper, {
			title: "On this computer",
			url: website.url,
			username: "mira",
		});
		await helper.evaluate(
			(id) => window.client.lock(id),
			await accountId(helper),
		);
		await expect.poll(() => session(helper)).toBe("locked");
		await visit("login");
		await page.click("[name=user]");
		const find = () =>
			page.frames().find((it) => it.url().endsWith("/list.html"));
		await expect.poll(() => find() !== undefined).toBe(true);
		const unlockIt = find()?.getByRole("button", { name: "Unlock" });
		await unlockIt?.hover();
		await page.waitForTimeout(800);
		await unlockIt?.click();
		await expect.poll(text).toContain("Hello, Mira");
		await expect.poll(find).toBeUndefined();
		await type(PASSWORD);
		await click("Unlock");
		await expect.poll(() => session(helper)).toBe("unlocked");
		// They go on where they were, and the window is out of the way.
		await expect.poll(text).toBe("");
		await expect.poll(find).toBeDefined();
		await expect(page.locator("[name=user]")).toBeFocused();
	});
});

test("a card and an address go into a checkout", async () => {
	await withWindow(async ({ page, helper, visit, text, click }) => {
		await expectItems(helper);
		await helper.evaluate(
			async (accountId) => {
				const { client } = window;
				const items = client.items(accountId).getSnapshot();
				if (items.state !== "ready") throw new Error("nothing is here");
				const vaultId = items.value.vaults[0]?.vaultId ?? "";
				const drafts: Parameters<typeof client.createItem>[0]["draft"][] = [
					{
						category: "credit-card",
						data: {
							title: "Family card",
							cardNumber: "4242424242424242",
							expiryDate: "08/29",
							customFields: [],
							tags: [],
						},
					},
					{
						category: "identity",
						data: {
							title: "Mira at home",
							firstName: "Mira",
							lastName: "Sommer",
							addresses: [
								{
									id: "1",
									street: "Amselgrund 12",
									city: "Leinestadt",
									state: "",
									zip: "37073",
									country: "Germany",
								},
							],
							phoneNumbers: [],
							customFields: [],
							tags: [],
						},
					},
				];
				for (const draft of drafts)
					await client.createItem({ accountId, vaultId, draft });
			},
			await accountId(helper),
		);
		const open = async (path: string) => {
			await visit(path);
			await page.bringToFront();
			await helper.evaluate(() => chrome.action.openPopup());
		};
		const typed = () =>
			page
				.locator("input, select")
				.evaluateAll((fields) =>
					fields.map((field) => (field as HTMLInputElement).value),
				);
		await open("checkout");
		await click("Mira at home");
		await click("Fill in");
		const address = ["Mira Sommer", "Amselgrund 12", "37073"];
		await expect.poll(typed).toEqual([...address, "", "", ""]);
		await expect.poll(text).toBe("");

		await page.bringToFront();
		await helper.evaluate(() => chrome.action.openPopup());
		await click("Family card");
		await click("Fill in");
		const card = ["4242424242424242", "08", "2029"];
		await expect.poll(typed).toEqual([...address, ...card]);
		await expect.poll(text).toBe("");

		// Only what somebody can see, and only where they were.
		await visit("greedy");
		// They only prove something if they are really hidden.
		expect(
			await page.evaluate(() => {
				const styleOf = (name: string) => {
					const field = document.querySelector(`[name=${name}]`);
					return getComputedStyle(field ?? document.body);
				};
				return [styleOf("filtered").filter, styleOf("clipped").clipPath];
			}),
		).toEqual(["opacity(0.05)", "inset(100%)"]);
		await page.click("[name=shown-zip]");
		await page.bringToFront();
		await helper.evaluate(() => chrome.action.openPopup());
		await click("Mira at home");
		const named =
			"Goes into the page: Name, Street and number, Postal code, Country";
		await expect.poll(text).toContain(named);
		await click("Fill in");
		await expect.poll(text).toBe("");
		const filled = () =>
			page
				.locator("input")
				.evaluateAll((inputs) =>
					inputs.flatMap((input) =>
						(input as HTMLInputElement).value
							? [(input as HTMLInputElement).name]
							: [],
					),
				);
		// The country has a field in the colour of the page, so its name is what somebody can see.
		const given = ["shown-name", "shown-street", "shown-zip", "painted"];
		await expect.poll(filled).toEqual(given);

		// The same in the list, also when the page wants more meanwhile.
		await visit("greedy");
		await page.click("[name=shown-zip]");
		const row = () =>
			page
				.frames()
				.find((it) => it.url().endsWith("/list.html"))
				?.getByRole("menuitem", { name: "Mira at home" });
		await expect.poll(() => row()?.textContent()).toContain(named);
		await page.evaluate(() => {
			const more = document.createElement("input");
			more.name = "later";
			more.autocomplete = "address-level2";
			document.querySelector("form")?.append(more);
		});
		await row()?.hover();
		await page.waitForTimeout(800);
		await row()?.click();
		await expect.poll(filled).toEqual(given);

		// With so little room the end of the row is cut off. The first press only shows it.
		await visit("greedy");
		await page.evaluate(() => {
			const field = document.querySelector<HTMLElement>("[name=shown-zip]");
			if (field)
				field.style.cssText = `position:fixed;left:400px;top:80px;width:320px;height:${innerHeight - 160}px`;
		});
		await page.click("[name=shown-zip]");
		await expect.poll(() => row()?.textContent()).toContain("Goes into");
		const isWhole = () =>
			row()?.evaluate(
				(it) => it.getBoundingClientRect().bottom <= innerHeight + 1,
			);
		expect(await isWhole()).toBe(false);
		const at = { position: { x: 100, y: 10 } };
		await row()?.hover(at);
		await page.waitForTimeout(800);
		await row()?.click(at);
		await expect.poll(isWhole).toBe(true);
		expect(await filled()).toEqual([]);
		await page.waitForTimeout(800);
		await row()?.click();
		await expect.poll(filled).toContain("shown-name");
	});
});

test("a click on a page with hundreds of fields goes on at once", async () => {
	const page = await browser.newPage();
	const { port } = new URL(website.url);
	await page.goto(`http://fields.localhost:${port}/fields`);
	await page.waitForTimeout(500);
	const times: number[] = [];
	for (const [field, count] of [
		["button", 6],
		["p", 6],
		["[name=f250]", 1],
		["[name=f251]", 1],
		["[name=f252]", 1],
	] as const)
		for (let n = 0; n < count; n++) {
			await page.click(field);
			times.push(
				await page.evaluate(
					() => (window as unknown as { clicked: number }).clicked,
				),
			);
		}
	const longest = Math.max(...times);
	console.log(`clicks: ${times.map((it) => it.toFixed(1)).join(" ")} ms`);
	// Nobody notices this much, also when the computer has a lot to do.
	expect(longest).toBeLessThan(30);
	await page.close();
});

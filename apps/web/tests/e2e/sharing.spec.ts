import type { Browser, Locator, Page } from "@playwright/test";
import { nanoid } from "nanoid";
import {
	expect,
	generateTestLoginItem,
	generateTestUser,
	signIn,
	signUp,
	type TestUser,
	test,
} from "../fixtures/auth";
import { mailOutboxNow, waitForCode } from "../fixtures/mail-outbox";
import { uiText, uiTextIn } from "../fixtures/messages";
import {
	confirmAlertDialog,
	copyShareLink,
	createShareLink,
	expireShareLinksForItem,
	openShareForm,
	openShareHistory,
	revokeButton,
} from "../fixtures/sharing";
import {
	addLine,
	createItem,
	createVault,
	cssAttributeValue,
	expectAllSent,
	gotoRoute,
	itemCard,
	openItem,
	returnToTab,
	toastWithText,
	unlock,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

/**
 * Share links end to end: the owner-side dialogs, and what the recipient gets
 * when they open the URL in a browser that has never seen this account.
 *
 * One signup for the whole file, on a throwaway context - PBKDF2 at 600k
 * iterations plus SRP and RSA key generation is far too expensive to repeat per
 * test.
 *
 * No test here needs a second *account*: a share link is explicitly for someone
 * who has none, so every recipient is an anonymous browser context.
 */

/** One SRP handshake, a vault, an item, a share link and a recipient context. */
const TEST_BUDGET_MS = 180000;

/** What the recipient page says. */
const RECIPIENT_COPY = {
	notFoundTitle: uiText("share_page_unknown_title"),
	expiredTitle: uiText("share_page_expired_title"),
	revokedTitle: uiText("share_page_revoked_title"),
	exhaustedTitle: uiText("share_page_used_title"),
	decryptionFailedTitle: uiText("share_page_cut_title"),
	missingKey: uiText("share_page_cut_text"),
	emailGateTitle: uiText("share_page_only_you"),
	sendCode: uiText("recover_email_action"),
	verifyAndAccess: uiText("share_page_code_action"),
	fieldWebsite: uiText("item_value_website"),
	fieldUsername: uiText("item_step_username"),
	fieldPassword: uiText("item_step_password"),
};

// A link that nobody has copied is not left without a question,
// and reading the clipboard back needs both halves of the permission.
test.use({ permissions: ["clipboard-read", "clipboard-write"] });

let user: TestUser;

test.beforeAll(async ({ browser }) => {
	test.setTimeout(300000);
	const context = await browser.newContext();
	try {
		user = await signUp(await context.newPage(), generateTestUser());
	} finally {
		await context.close();
	}
});

/** The row of the shared Item that holds one field. */
function sharedField(page: Page, label: string): Locator {
	return page.locator(
		`[data-testid="shared-row"][data-label="${cssAttributeValue(label)}"]`,
	);
}

/** The one thing a recipient probably came for: the password of a login. */
const sharedMain = (page: Page) => page.getByTestId("shared-main");

/**
 * A per-test recipient address. Lowercase on purpose: the share dialog
 * lowercases every address it accepts, so a mixed-case one would never match
 * the badge it renders.
 */
function recipientAddress(): string {
	return `share-recipient-${nanoid(8).toLowerCase()}@test.bittery.com`;
}

/** Sign in and put one fresh login item in a fresh vault, ready to share. */
async function signInWithItem(
	page: Page,
): Promise<{ itemId: string; item: ReturnType<typeof generateTestLoginItem> }> {
	await signIn(page, user);
	await createVault(page, `Sharing ${nanoid(6)}`);
	const item = generateTestLoginItem();
	const itemId = await createItem(page, "login", async (sheet) => {
		await sheet.locator("#title").fill(item.title);
		await sheet.locator("#username").fill(item.username);
		await sheet.locator("#password").fill(item.password);
		await sheet.locator("#url").fill(item.url);
	});
	return { itemId, item };
}

/**
 * Open a URL in a browser context that has never held this account.
 *
 * `ready` names the screen this recipient is expected to get, because
 * `/share/$token` renders a different one per link state and shares no wrapper
 * between them - and because a context this cold is the likeliest place for a
 * route chunk to stall (see `gotoRoute`).
 */
async function openAsRecipient(
	browser: Browser,
	url: string,
	ready: (page: Page) => Locator,
	locale?: string,
): Promise<{ page: Page; close: () => Promise<void> }> {
	const context = await browser.newContext({ locale });
	const page = await context.newPage();
	await gotoRoute(page, url, ready(page));
	return { page, close: () => context.close() };
}

test("a share link only decrypts with its fragment key, and reveals the item", async ({
	page,
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const { item } = await signInWithItem(page);

	// Created without copying, so the card asks before it closes.
	const shareUrl = await createShareLink(page, { copyBeforeClose: false });
	const done = page.getByTestId("share-done-button");
	await done.click();
	const question = page.getByTestId("loss-question");
	await expect(question).toContainText(uiText("share_leave_text"));
	await question.getByRole("button", { name: uiText("share_stay") }).click();
	await expect(question).toBeHidden();

	await copyShareLink(page);
	await expect
		.poll(() => page.evaluate(() => navigator.clipboard.readText()))
		.toBe(shareUrl);
	await done.click();
	await expect(page.getByTestId("share-link-value")).toHaveCount(0);

	// Same token, fragment dropped or cut off by a chat: the page must refuse before offering
	// any action, because an access that could never decrypt would still be spent.
	for (const cut of [
		shareUrl.slice(0, shareUrl.indexOf("#")),
		shareUrl.slice(0, -8),
	]) {
		const stripped = await openAsRecipient(browser, cut, (view) =>
			view.getByText(RECIPIENT_COPY.decryptionFailedTitle),
		);
		try {
			await expect(
				stripped.page.getByText(RECIPIENT_COPY.missingKey),
			).toBeVisible();
			await expect(
				stripped.page.getByTestId("share-reveal-button"),
			).toHaveCount(0);
		} finally {
			await stripped.close();
		}
	}

	const recipient = await openAsRecipient(browser, shareUrl, (view) =>
		view.getByRole("heading", { name: uiText("share_page_sent") }),
	);
	try {
		const view = recipient.page;
		await expect(view.getByTestId("share-opens-once")).toHaveCount(0);
		await view.getByTestId("share-reveal-button").click();

		await expect(view.getByText(item.title, { exact: true })).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await expect(sharedField(view, RECIPIENT_COPY.fieldUsername)).toContainText(
			item.username,
		);
		const website = sharedField(view, RECIPIENT_COPY.fieldWebsite);
		await expect(website).toContainText(item.url.replace("https://", ""));
		await expect(website.getByRole("link")).toHaveAttribute("href", item.url);

		// The password arrives concealed; only the button beside it un-conceals it.
		const password = sharedMain(view);
		await expect(password).not.toContainText(item.password);
		await password
			.getByRole("button", { name: uiText("ui_show"), exact: true })
			.click();
		await expect(password).toContainText(item.password);
	} finally {
		await recipient.close();
	}
});

test("the recipient gets the own fields and further websites of a login, and all of an identity", async ({
	page,
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS * 2);
	await signIn(page, user);
	await createVault(page, `Sharing ${nanoid(6)}`);
	await createItem(page, "login", async (sheet) => {
		await sheet.locator("#title").fill("Everything about the bank");
		await sheet.locator("#url").fill("https://bank.example.com");
		await addLine(page, uiText("form_another_website"));
		await page.keyboard.type("https://cards.example.com");
		await addLine(page, uiText("form_own_field"));
		await page.keyboard.type("Branch");
		await page.keyboard.press("Tab");
		await page.keyboard.type("Berlin");
	});
	const loginLink = await createShareLink(page);

	await createItem(page, "identity", async (sheet) => {
		await sheet.locator("#title").fill("Ada");
		await sheet.locator("#firstName").fill("Ada");
		await sheet.locator("#lastName").fill("Lovelace");
		await addLine(page, uiText("item_value_passport"));
		await sheet.locator("#passportNumber").fill("C01X00T47");
		await sheet
			.getByRole("textbox", { name: uiText("item_value_phone") })
			.fill("+49 30 1234567");
		await sheet
			.getByRole("textbox", { name: uiText("form_street") })
			.fill("12 St James Square");
	});
	const identityLink = await createShareLink(page);

	for (const [link, shown] of [
		[
			loginLink,
			[
				["", "bank.example.com"],
				["", "cards.example.com"],
				["Branch", "Berlin"],
			],
		],
		[
			identityLink,
			[
				[
					uiText("vaults_detail_items_form_identity_field_passport_number"),
					"C01X00T47",
				],
				[
					uiText("vaults_detail_items_form_identity_phone_type_mobile"),
					"+49 30 1234567",
				],
				// The name stands above the address, as on a letter.
				[uiText("item_step_postal_address"), "Ada Lovelace"],
				[uiText("item_step_postal_address"), "12 St James Square"],
			],
		],
	] as const) {
		const recipient = await openAsRecipient(browser, link, (view) =>
			view.getByTestId("share-reveal-button"),
		);
		try {
			const view = recipient.page;
			await view.getByTestId("share-reveal-button").click();
			const item = view.getByTestId("shared-item");
			await expect(item).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
			for (const secret of await item
				.getByRole("button", { name: /^Show / })
				.all())
				await secret.click();
			for (const [label, value] of shown)
				await expect(
					label === "" ? item : sharedField(view, label),
				).toContainText(value);
		} finally {
			await recipient.close();
		}
	}
});

test("a German browser gets the recipient page in German", async ({
	page,
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const { item } = await signInWithItem(page);
	const shareUrl = await createShareLink(page);
	const german = (key: string) => uiTextIn("de", key);

	const recipient = await openAsRecipient(
		browser,
		shareUrl,
		(view) => view.getByRole("heading", { name: german("share_page_sent") }),
		"de-DE",
	);
	try {
		const view = recipient.page;
		await view.getByTestId("share-reveal-button").click();
		await expect(sharedField(view, german("item_step_username"))).toContainText(
			item.username,
			{ timeout: VAULT_READY_TIMEOUT_MS },
		);
		await expect(
			view.getByRole("button", { name: "Passwort kopieren", exact: true }),
		).toBeVisible();

		// The other language is one click away, and this browser does not keep it.
		await view.getByRole("button", { name: "English", exact: true }).click();
		await expect(sharedField(view, uiText("item_step_username"))).toBeVisible();
		await expect(view.getByText(item.title, { exact: true })).toBeVisible();
		expect((await keptInBrowser(view)).local).toEqual([]);
	} finally {
		await recipient.close();
	}
});

test("a one-time link is spent by the first reveal", async ({
	page,
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const { item } = await signInWithItem(page);
	const shareUrl = await createShareLink(page, { oneTimeUse: true });

	const recipient = await openAsRecipient(browser, shareUrl, (view) =>
		view.getByTestId("share-opens-once"),
	);
	try {
		const view = recipient.page;
		await view.getByTestId("share-reveal-button").click();
		await expect(view.getByText(item.title, { exact: true })).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});

		// A reload is the cheapest proof the link is spent: the decrypted item
		// lives in component state only, so the page has to ask the server again.
		await view.reload();
		await expect(view.getByText(RECIPIENT_COPY.exhaustedTitle)).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await expect(view.getByTestId("share-reveal-button")).toHaveCount(0);
	} finally {
		await recipient.close();
	}

	const history = await openShareHistory(page);
	await expect(
		history.getByText(
			[
				uiText("share_link_used"),
				uiText("share_opened_once"),
				uiText("share_once_word"),
			].join(", "),
		),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	// A spent link is no longer revocable, so its revoke action is gone.
	await expect(revokeButton(page)).toHaveCount(0);
});

test("an expired link tells the recipient it expired", async ({
	page,
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const { itemId } = await signInWithItem(page);
	const shareUrl = await createShareLink(page, { expiresIn: "1hour" });

	// The shortest expiry the form offers is an hour and the server stamps
	// `expires_at` from its own clock, so backdating the row is the only way to
	// reach this state without sleeping - see `expireShareLinksForItem`.
	expireShareLinksForItem(itemId);

	const recipient = await openAsRecipient(browser, shareUrl, (view) =>
		view.getByText(RECIPIENT_COPY.expiredTitle),
	);
	try {
		await expect(recipient.page.getByTestId("share-reveal-button")).toHaveCount(
			0,
		);
	} finally {
		await recipient.close();
	}

	const history = await openShareHistory(page);
	await expect(history.getByText(uiText("share_link_expired"))).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(revokeButton(page)).toHaveCount(0);
});

test("revoking a link disables it for the recipient", async ({
	page,
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const { item } = await signInWithItem(page);
	const shareUrl = await createShareLink(page);

	await openShareHistory(page);
	await expect(revokeButton(page)).toHaveCount(1, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});

	// The button only opens the question, because nobody can take this back.
	await revokeButton(page).click();
	await confirmAlertDialog(page, uiText("share_revoke"));
	await expect(toastWithText(page, uiText("share_revoked"))).toBeVisible();

	// A deliberate Runtime restart requires real Quick Unlock before reading persisted revocation.
	await page.reload();
	await expect(page.getByTestId("unlock-form")).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await unlock(page, user.password);
	await openItem(page, item.title);
	const refreshed = await openShareHistory(page);
	await expect(refreshed.getByText(uiText("share_link_revoked"))).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(revokeButton(page)).toHaveCount(0);

	const recipient = await openAsRecipient(browser, shareUrl, (view) =>
		view.getByText(RECIPIENT_COPY.revokedTitle),
	);
	try {
		await expect(recipient.page.getByTestId("share-reveal-button")).toHaveCount(
			0,
		);
	} finally {
		await recipient.close();
	}
});

test("share history counts the access and the access log records it", async ({
	page,
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const { item } = await signInWithItem(page);
	const shareUrl = await createShareLink(page);

	const history = await openShareHistory(page);
	await expect(history.getByText(uiText("share_opened_never"))).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await history.getByTestId("share-accesses-button").click();
	await expect(history.getByText(uiText("share_accesses_none"))).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await page.keyboard.press("Escape");
	await expect(history).toBeHidden();

	const recipient = await openAsRecipient(browser, shareUrl, (view) =>
		view.getByTestId("share-reveal-button"),
	);
	try {
		await recipient.page.getByTestId("share-reveal-button").click();
		await expect(
			recipient.page.getByText(item.title, { exact: true }),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	} finally {
		await recipient.close();
	}

	const reopened = await openShareHistory(page);
	await expect(reopened.getByText(uiText("share_opened_once"))).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await reopened.getByTestId("share-accesses-button").click();
	await expect(reopened.getByTestId("share-access")).toHaveCount(1, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(reopened.getByTestId("share-access")).toContainText(
		uiText("share_access_ok"),
	);
});

/** Asks for a code at this address and waits until the page wants it. */
async function askForCode(view: Page, email: string) {
	await view.locator("#email").fill(email);
	// Watermark before the request, or the code lands "before" the wait.
	const since = mailOutboxNow();
	await view.getByRole("button", { name: RECIPIENT_COPY.sendCode }).click();
	await expect(
		view.getByTestId("code-input").locator("input").first(),
	).toBeFocused({ timeout: VAULT_READY_TIMEOUT_MS });
	return since;
}

async function enterCode(view: Page, code: string): Promise<void> {
	await view.getByTestId("code-input").locator("input").first().click();
	for (const digit of code) await view.keyboard.press(digit);
	await view
		.getByRole("button", { name: RECIPIENT_COPY.verifyAndAccess })
		.click();
}

test("an email-restricted link needs the code from the recipient's mailbox", async ({
	page,
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const { item } = await signInWithItem(page);
	const recipientEmail = recipientAddress();
	const shareUrl = await createShareLink(page, {
		accessMode: "email-restricted",
		allowedEmail: recipientEmail,
	});

	const recipient = await openAsRecipient(browser, shareUrl, (view) =>
		view.getByText(RECIPIENT_COPY.emailGateTitle),
	);
	try {
		const view = recipient.page;
		// An email-restricted link never offers the anyone-mode reveal action.
		await expect(view.getByTestId("share-reveal-button")).toHaveCount(0);

		const since = await askForCode(view, recipientEmail);
		const code = await waitForCode({
			purpose: "share_email",
			email: recipientEmail,
			since,
		});
		// A wrong code is refused and uses nothing up.
		await enterCode(view, code === "000000" ? "111111" : "000000");
		await expect(view.getByRole("alert")).toHaveText(
			uiText("share_page_refused"),
		);
		await enterCode(view, code);

		await expect(view.getByText(item.title, { exact: true })).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await expect(sharedField(view, RECIPIENT_COPY.fieldUsername)).toContainText(
			item.username,
		);
	} finally {
		await recipient.close();
	}

	// The owner sees whom the link is for, and that this address has opened it.
	const history = await openShareHistory(page);
	await expect(
		history.getByText(uiText("share_only", { people: recipientEmail })),
	).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await history.getByTestId("share-accesses-button").click();
	await expect(
		history
			.getByTestId("share-access")
			.filter({ hasText: uiText("share_access_ok") }),
	).toContainText(recipientEmail, { timeout: VAULT_READY_TIMEOUT_MS });
});

test("a share link needs a connection, and one whose answer was lost can be revoked", async ({
	page,
	context,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signInWithItem(page);
	await expectAllSent(page);
	const form = await openShareForm(page);
	const problem = page.getByTestId("share-problem");
	const requestLink = async () => {
		await page.getByTestId("share-create-button").click();
		await expect(problem).toHaveText(uiText("share_needs_server"), {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await expect(page.getByTestId("share-link-value")).toHaveCount(0);
	};

	await context.setOffline(true);
	await requestLink();
	await context.setOffline(false);

	// The Server creates this link, and its answer never arrives.
	await context.route("**/api/v1/items/*/share-links", async (route) => {
		if (route.request().method() !== "POST") return route.fallback();
		await route.fetch();
		await route.abort("connectionreset");
	});
	await requestLink();
	await context.unroute("**/api/v1/items/*/share-links");
	await form
		.getByRole("button", { name: uiText("cancel"), exact: true })
		.click();

	// Only the lost link exists. The offline attempt was never sent later.
	const history = await openShareHistory(page);
	await expect(revokeButton(page)).toHaveCount(1, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await revokeButton(page).click();
	await confirmAlertDialog(page, uiText("share_revoke"));
	await expect(history.getByText(uiText("share_link_revoked"))).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
});

test("an unusable share token shows the not-found page", async ({
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS);

	// A well-formed token that was never issued, and a malformed one the server
	// rejects on length alone - both are dead ends for the recipient.
	for (const token of ["a".repeat(32), "not-a-token"]) {
		const recipient = await openAsRecipient(
			browser,
			`/share/${token}#${nanoid(16)}`,
			(view) => view.getByText(RECIPIENT_COPY.notFoundTitle, { exact: true }),
		);
		try {
			await expect(
				recipient.page.getByTestId("share-reveal-button"),
			).toHaveCount(0);
		} finally {
			await recipient.close();
		}
	}
});

test("two people get one link each, and each link opens once and only for its person", async ({
	page,
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const { item } = await signInWithItem(page);
	const people = [recipientAddress(), recipientAddress()] as const;
	const form = await openShareForm(page);
	await form
		.getByRole("radio", { name: uiText("share_certain_people") })
		.click();
	await form.getByTestId("share-email").fill(`${people[0]},`);
	await form.getByTestId("share-email").fill(people[1]);
	await form.getByTestId("share-once").click();
	await form.getByTestId("share-create-button").click();

	// "Copy all" writes one line for each person: the address and the link.
	await expect(page.getByTestId("share-copy-button")).toHaveCount(2, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await page.context().grantPermissions(["clipboard-read", "clipboard-write"]);
	await page.getByTestId("share-copy-all-button").click();
	await expect(
		page.locator("[data-testid=created-link][data-copied]"),
	).toHaveCount(2);
	const copied = await page.evaluate(() => navigator.clipboard.readText());
	const urls = new Map(
		copied.split("\n").map((line) => line.split(" ") as [string, string]),
	);
	expect([...urls.keys()]).toEqual([...people]);
	expect(new Set(urls.values()).size).toBe(2);
	await page.getByTestId("share-done-button").click();

	for (const [index, email] of people.entries()) {
		const url = urls.get(email) ?? "";
		const other = people[1 - index] ?? "";
		const recipient = await openAsRecipient(browser, url, (view) =>
			view.getByText(RECIPIENT_COPY.emailGateTitle),
		);
		try {
			const view = recipient.page;
			// The other person gets no code for this one.
			await view.locator("#email").fill(other);
			await view.getByRole("button", { name: RECIPIENT_COPY.sendCode }).click();
			await expect(view.getByRole("alert")).toHaveText(
				uiText("share_page_refused"),
			);
			await expect(view.getByTestId("code-input")).toHaveCount(0);
			const since = await askForCode(view, email);
			await enterCode(
				view,
				await waitForCode({ purpose: "share_email", email, since }),
			);
			await expect(view.getByText(item.title, { exact: true })).toBeVisible({
				timeout: VAULT_READY_TIMEOUT_MS,
			});
		} finally {
			await recipient.close();
		}
		const again = await openAsRecipient(browser, url, (view) =>
			view.getByText(uiText("share_page_used_title")),
		);
		await again.close();
	}
});

test("an email-restricted link cannot be created without an address", async ({
	page,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signInWithItem(page);
	const form = await openShareForm(page);
	await form
		.getByRole("radio", { name: uiText("share_certain_people") })
		.click();
	await form.getByTestId("share-create-button").click();
	await expect(form.getByRole("alert")).toHaveText(
		uiText("form_problem_email"),
	);
	await expect(form.getByTestId("share-email")).toBeFocused();
	await expect(page.getByTestId("share-link-value")).toHaveCount(0);

	await form.getByTestId("share-email").fill(recipientAddress());
	await form.getByTestId("share-create-button").click();
	await expect(page.getByTestId("share-link-value")).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
});

/** What this browser keeps of Bittery, apart from the language and the theme that somebody chose. */
function keptInBrowser(page: Page) {
	return page.evaluate(async () => ({
		databases: (await indexedDB.databases()).map(({ name }) => name),
		local: Object.keys(localStorage),
		session: Object.keys(sessionStorage).filter((key) =>
			key.startsWith("bittery"),
		),
		locks: ((await navigator.locks.query()).held ?? []).map(({ name }) => name),
	}));
}

test("opening a link leaves nothing in the browser of a stranger", async ({
	page,
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const { item } = await signInWithItem(page);
	const shareUrl = await createShareLink(page);

	const recipient = await openAsRecipient(
		browser,
		shareUrl,
		(view) => view.getByTestId("share-reveal-button"),
		"de-DE",
	);
	try {
		const view = recipient.page;
		await view.getByTestId("share-reveal-button").click();
		await expect(view.getByText(item.title, { exact: true })).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		expect(await keptInBrowser(view)).toEqual({
			databases: [],
			local: [],
			session: [],
			locks: [],
		});
		expect(view.workers()).toEqual([]);
	} finally {
		await recipient.close();
	}
});

test("a one-time link survives when the browser cannot load what opens it", async ({
	page,
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const { item } = await signInWithItem(page);
	const shareUrl = await createShareLink(page, { oneTimeUse: true });

	const context = await browser.newContext();
	try {
		const view = await context.newPage();
		await view.route("**/index_bg.wasm*", (route) => route.abort());
		const reveal = view.getByTestId("share-reveal-button");
		await gotoRoute(view, shareUrl, reveal);
		await reveal.click();
		await expect(
			view.getByRole("heading", { name: uiText("share_page_offline_title") }),
		).toBeVisible();

		await view.unroute("**/index_bg.wasm*");
		await view
			.getByRole("button", { name: uiText("outside_silent_retry") })
			.click();
		await reveal.click();
		await expect(view.getByText(item.title, { exact: true })).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
	} finally {
		await context.close();
	}
});

test("a link opens in a browser that forbids storage", async ({
	page,
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const { item } = await signInWithItem(page);
	const shareUrl = await createShareLink(page);

	const context = await browser.newContext();
	try {
		await context.addInitScript(() => {
			for (const name of ["localStorage", "sessionStorage", "indexedDB"])
				Object.defineProperty(window, name, {
					get: () => {
						throw new DOMException("denied", "SecurityError");
					},
				});
		});
		const view = await context.newPage();
		await gotoRoute(view, shareUrl, view.getByTestId("share-reveal-button"));
		await view.getByTestId("share-reveal-button").click();
		await expect(view.getByText(item.title, { exact: true })).toBeVisible({
			timeout: VAULT_READY_TIMEOUT_MS,
		});
	} finally {
		await context.close();
	}
});

test("a link opens beside a signed-in Account without touching it", async ({
	page,
	context,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const { item } = await signInWithItem(page);
	const shareUrl = await createShareLink(page);
	const before = await keptInBrowser(page);

	const view = await context.newPage();
	await gotoRoute(view, shareUrl, view.getByTestId("share-reveal-button"));
	await view.getByTestId("share-reveal-button").click();
	await expect(view.getByText(item.title, { exact: true })).toBeVisible({
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	expect(view.workers()).toEqual([]);
	const { local, locks } = await keptInBrowser(view);
	expect(local.sort()).toEqual(before.local.sort());
	expect(locks.filter((name) => name?.startsWith("bittery:tab:"))).toEqual(
		before.locks.filter((name) => name?.startsWith("bittery:tab:")),
	);
	await expect(itemCard(page)).toBeVisible();
});

test("one tab starts one Runtime, however it moves between a link and the app", async ({
	page,
}) => {
	const link = page.getByRole("heading", {
		name: uiText("share_page_unknown_title"),
	});
	const form = page.getByTestId("signin-form");
	await gotoRoute(page, `/share/${nanoid(32)}#${nanoid(16)}`, link);
	expect(page.workers()).toEqual([]);

	// The page has no link into the app, so only the address leads there.
	await page.evaluate(() => window.history.pushState(null, "", "/login"));
	await expect(form).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	expect(page.workers()).toHaveLength(1);
	const [worker] = page.workers();
	await page.goBack();
	await expect(link).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	await page.goForward();
	await expect(form).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	expect(page.workers()).toEqual([worker]);
	await page.goto("/login");
	await expect(form).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	expect(page.workers()).toHaveLength(1);
});

test("a stranger learns when the answer was lost, because the link may be used up", async ({
	page,
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	await signInWithItem(page);
	const shareUrl = await createShareLink(page, { oneTimeUse: true });
	const recipient = await openAsRecipient(browser, shareUrl, (view) =>
		view.getByTestId("share-reveal-button"),
	);
	try {
		const view = recipient.page;
		await view.route("**/accesses", async (route) => {
			await route.fetch();
			await route.abort("connectionreset");
		});
		await view.getByTestId("share-reveal-button").click();
		await expect(
			view.getByRole("heading", { name: uiText("share_page_lost_title") }),
		).toBeFocused({ timeout: VAULT_READY_TIMEOUT_MS });
		await view
			.getByRole("button", { name: uiText("outside_silent_retry") })
			.click();
		await expect(
			view.getByRole("heading", { name: RECIPIENT_COPY.exhaustedTitle }),
		).toBeVisible({ timeout: VAULT_READY_TIMEOUT_MS });
	} finally {
		await recipient.close();
	}
});

test("a stranger sees who sent the link, before and after opening it", async ({
	page,
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const { item } = await signInWithItem(page);
	const shareUrl = await createShareLink(page, { showSenderName: true });
	const recipient = await openAsRecipient(browser, shareUrl, (view) =>
		view.getByRole("heading", {
			name: uiText("share_page_sent_by", { name: user.name }),
		}),
	);
	try {
		const view = recipient.page;
		// Everybody chooses their own name. What cannot be chosen is the Server it comes from.
		await expect(view.locator("footer")).toContainText("localhost:3011");
		await view.getByTestId("share-reveal-button").click();
		const shared = view.getByTestId("shared-item");
		await expect(shared).toContainText(item.title, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});
		await expect(shared).toContainText(
			uiText("share_page_from", { name: user.name }),
		);
	} finally {
		await recipient.close();
	}
});

test("what a link opened once stays, also when somebody comes back to the page", async ({
	page,
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const { item } = await signInWithItem(page);
	const shareUrl = await createShareLink(page, { oneTimeUse: true });
	const context = await browser.newContext();
	try {
		const view = await context.newPage();
		await view.clock.install();
		const reveal = view.getByTestId("share-reveal-button");
		await gotoRoute(view, shareUrl, reveal);
		await reveal.click();
		const shared = view.getByTestId("shared-item");
		await expect(shared).toContainText(item.title, {
			timeout: VAULT_READY_TIMEOUT_MS,
		});

		// Somebody types the password into another tab and needs the user name after that.
		await view.clock.fastForward("05:00");
		await returnToTab(view);
		await view.clock.runFor(2000);
		await view.waitForTimeout(1500);
		await expect(shared).toContainText(item.username);
	} finally {
		await context.close();
	}
});

test("the page with all links ends one of them, and the preview uses none up", async ({
	page,
	browser,
}) => {
	test.setTimeout(TEST_BUDGET_MS);
	const { item } = await signInWithItem(page);
	const shareUrl = await createShareLink(page, {
		oneTimeUse: true,
		copyBeforeClose: false,
	});
	await page.getByTestId("share-preview-button").click();
	const preview = page.getByTestId("share-preview");
	await preview.getByTestId("share-reveal-button").click();
	await expect(preview.getByTestId("shared-item")).toContainText(item.title);
	await expect(preview.getByTestId("shared-item")).toContainText(item.username);
	await page.keyboard.press("Escape");
	await expect(preview).toHaveCount(0);
	await copyShareLink(page);

	await page.locator('.app-column a[href="/vaults/links"]').click();
	const row = page.getByTestId("own-link-row").filter({ hasText: item.title });
	await expect(row).toContainText(uiText("share_opened_never"), {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await row.getByTestId("share-revoke-button").click();
	await confirmAlertDialog(page, uiText("share_revoke"));
	await expect(row).toHaveCount(0, { timeout: VAULT_READY_TIMEOUT_MS });

	const recipient = await openAsRecipient(browser, shareUrl, (view) =>
		view.getByText(RECIPIENT_COPY.revokedTitle),
	);
	await recipient.close();
});

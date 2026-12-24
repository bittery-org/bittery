import { nanoid } from "nanoid";
import {
	expect,
	generateTestUser,
	signUp,
	signUpFromInvite,
	test,
} from "../fixtures/auth";
import { uiText } from "../fixtures/messages";
import {
	giveWaitingVaults,
	inviteMember,
	openPerson,
	openTeamPage,
} from "../fixtures/team";
import {
	createItem,
	createVault,
	expectAllSent,
	toastWithText,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

/**
 * What somebody could see before they lost access: the owner works through the list until it says that
 * everything is done, by changing a password and by ticking the others off.
 */
test("the passwords somebody could see are a list that gets shorter until all is done", async ({
	page,
	browser,
	context,
}) => {
	test.setTimeout(480_000);
	await context.grantPermissions(["clipboard-read", "clipboard-write"]);
	await signUp(page, generateTestUser());
	const suffix = nanoid(6);
	const sharedVault = `Shared ${suffix}`;
	const same = `Th3-Same-Passphrase-${suffix}`;
	const addLogin = (title: string, password: string) =>
		createItem(page, "login", async (form) => {
			await form.locator("#title").fill(title);
			await form.locator("#username").fill("lena");
			await form.locator("#password").fill(password);
		});
	// Elsewhere, but with a password that the person could see.
	await createVault(page, `Private ${suffix}`);
	await addLogin("Blog", same);
	await createVault(page, sharedVault, { type: "team" });
	await addLogin("Forum", same);
	await addLogin("Hausbank", `H4us-Passphrase-${suffix}`);
	await expectAllSent(page);

	const oskar = { ...generateTestUser(), name: "Oskar Lindner" };
	await openTeamPage(page);
	const invite = await inviteMember(page, oskar.email, "member", [sharedVault]);
	const otherContext = await browser.newContext();
	try {
		await signUpFromInvite(await otherContext.newPage(), invite, oskar);
		await giveWaitingVaults(page, oskar.email, [sharedVault]);
	} finally {
		await otherContext.close();
	}

	await openPerson(page, oskar.email);
	await page.getByTestId("remove-person").click();
	const question = page.getByTestId("remove-person-question");
	await expect(question).toContainText(
		uiText("members_could_see", { name: "Oskar", count: 3 }),
	);
	await question
		.getByRole("button", { name: uiText("members_remove", { name: "Oskar" }) })
		.click();

	const title = uiText("former_could_see_in", {
		name: "Oskar",
		count: 3,
		vault: sharedVault,
	});
	const notice = page.getByTestId("former-member");
	await expect(notice).toContainText(title, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await notice.getByRole("link", { name: uiText("former_look") }).click();
	await expect(
		page.getByRole("heading", { level: 1, name: title }),
	).toBeVisible();
	const row = (name: string) =>
		// By its own name, because another row may say that it has the same password.
		page
			.getByTestId("former-password-row")
			.filter({
				has: page.getByRole("button", { name: new RegExp(`^${name}`) }),
			});
	await expect(page.getByTestId("former-password-row")).toHaveCount(3);
	// What opens more than itself comes first, and what lies elsewhere says why it is here.
	await expect(page.getByTestId("former-password-row").first()).toContainText(
		"Hausbank",
	);
	await expect(row("Blog")).toContainText(
		uiText("former_same_as", { title: "Forum" }),
	);

	await row("Hausbank")
		.getByRole("button", { name: /^Hausbank/ })
		.click();
	const card = page.getByTestId("change-password-card");
	await expect(card).toContainText(
		uiText("change_why_seen", { name: "Oskar" }),
	);
	await card.getByRole("button", { name: uiText("change_go_on") }).click();
	await card.getByRole("button", { name: uiText("change_copy_new") }).click();
	await page.getByTestId("save-new-password").click();
	await expect(row("Hausbank")).toHaveCount(0, {
		timeout: VAULT_READY_TIMEOUT_MS,
	});
	await expect(page.getByRole("main")).toContainText(
		uiText("former_done", { count: 1 }),
	);

	// Whoever ticks off the wrong one takes it back.
	const tick = (name: string) =>
		row(name).getByRole("button", {
			name: uiText("former_tick", { title: name }),
		});
	await tick("Forum").click();
	await expect(row("Forum")).toHaveCount(0);
	await toastWithText(page, uiText("former_ticked", { title: "Forum" }))
		.getByRole("button", { name: uiText("undo") })
		.click();
	await expect(row("Forum")).toHaveCount(1);
	await tick("Forum").click();
	await expect(row("Forum")).toHaveCount(0);
	await tick("Blog").click();
	await expect(
		page.getByRole("heading", { level: 1, name: uiText("former_all_done") }),
	).toBeVisible();

	await page.getByRole("link", { name: uiText("import_to_team") }).click();
	await expect(notice).toHaveCount(0);
});

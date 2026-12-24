import {
	enterCredentials,
	expect,
	generateTestUser,
	signIn,
	signUp,
	signUpFromInvite,
	test,
} from "../fixtures/auth";
import { uiText } from "../fixtures/messages";
import {
	inviteMember,
	openPerson,
	openTeamPage,
	personRow,
} from "../fixtures/team";
import {
	createItem,
	expectAllSent,
	itemRow,
	returnToTab,
	toastWithText,
	VAULT_READY_TIMEOUT_MS,
} from "../fixtures/vault";

const soon = { timeout: VAULT_READY_TIMEOUT_MS };

test("whoever is removed and locked cannot sign in until somebody unlocks the Account", async ({
	page,
	browser,
}) => {
	test.setTimeout(480_000);
	const owner = generateTestUser();
	await signUp(page, owner);
	await openTeamPage(page);
	const oskar = { ...generateTestUser(), name: "Oskar Lindner" };
	const invite = await inviteMember(page, oskar.email);
	const otherContext = await browser.newContext();
	try {
		const oskarsPage = await otherContext.newPage();
		const registered = await signUpFromInvite(oskarsPage, invite, oskar);
		await createItem(oskarsPage, "login", async (form) => {
			await form.locator("#title").fill("Hausbank");
		});
		await expectAllSent(oskarsPage);

		await returnToTab(page);
		await expect(personRow(page, oskar.email)).toBeVisible(soon);
		await openPerson(page, oskar.email);
		await page.getByTestId("remove-person").click();
		const question = page.getByTestId("remove-person-question");
		const lock = question.getByRole("switch", { name: uiText("account_lock") });
		await expect(lock).not.toBeChecked();
		await lock.click();
		await question
			.getByRole("button", {
				name: uiText("members_remove", { name: "Oskar" }),
			})
			.click();
		await expect(
			toastWithText(page, uiText("person_removed_locked", { name: "Oskar" })),
		).toBeVisible(soon);
		await expect(personRow(page, oskar.email)).toHaveCount(0, soon);
		const locked = page.getByTestId("locked-account-row");
		await expect(locked).toContainText(oskar.email, soon);
		await expect(locked).toContainText(owner.name);

		await expect(
			oskarsPage.getByRole("heading", { name: uiText("left_team_title") }),
		).toBeVisible(soon);
		await enterCredentials(oskarsPage, registered);
		await expect(
			oskarsPage.getByText(uiText("error_account_locked")),
		).toBeVisible(soon);

		await locked
			.getByRole("button", {
				name: uiText("account_unlock_for", { name: oskar.name }),
			})
			.click();
		await expect(
			toastWithText(page, uiText("account_unlocked", { name: "Oskar" })),
		).toBeVisible(soon);
		await expect(locked).toHaveCount(0, soon);
		await oskarsPage.reload();
		await signIn(oskarsPage, registered);
		await expect(itemRow(oskarsPage, "Hausbank")).toBeVisible(soon);
	} finally {
		await otherContext.close();
	}
});

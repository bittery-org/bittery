import { afterEach, expect, mock, test } from "bun:test";
import { cleanup, fireEvent, screen } from "@testing-library/react";
import { navigate, openAccounts } from "../testing/open-account";

mock.module("./use-sign-up-is-open", () => ({
	useSignUpIsOpen: () => signUp,
}));
let signUp: object = { isOpen: false, isSilent: false };
const { AccountServerContext } = await import("./account-server");
const { LoginPage } = await import("./login-page");

afterEach(cleanup);

/** Two Accounts have ended here, and the third one is still good. */
async function show(onAddAccount?: () => void, isLocked = false) {
	const account = await openAccounts("ended", "endedToo", "good");
	if (isLocked) await account.lock();
	else await account.end("ended", "endedToo");
	account.render(
		<AccountServerContext.Provider
			value={{ url: "https://ended.example.test" } as never}
		>
			<LoginPage onAddAccount={onAddAccount} />
		</AccountServerContext.Provider>,
	);
	await account.settled();
	return account;
}

test("from an Account that has ended a way leads to one that is still here", async () => {
	for (const answers of [true, false]) {
		signUp = answers
			? { isOpen: false, isSilent: false }
			: { isOpen: undefined, isSilent: true, askAgain() {}, isAsking: false };
		const account = await show(() => {});
		const here = () => account.runtime.session().getSnapshot().accountId;
		expect(here()).toBe("ended");
		fireEvent.click(screen.getByTestId("use-different-account"));
		await account.settled();
		const others = screen.getAllByTestId("other-account");
		expect(others).toHaveLength(2);
		const good = others.find((it) => it.dataset.access !== "signedOut");
		fireEvent.click(good as HTMLElement);
		await account.settled();
		expect(here()).toBe("good");
		cleanup();
		await account.runtime.close();
	}
});

test("whoever goes on with an Account that is open already is in the app at once", async () => {
	signUp = { isOpen: false, isSilent: false };
	for (const isLocked of [true, false]) {
		navigate.mockClear();
		const account = await show(() => {}, isLocked);
		fireEvent.click(screen.getByTestId("use-different-account"));
		await account.settled();
		const good = screen
			.getAllByTestId("other-account")
			.find((it) => it.dataset.access === "unlocked");
		fireEvent.click(good as HTMLElement);
		await account.settled();
		expect(navigate.mock.calls).toEqual([[{ href: "/vaults", replace: true }]]);
		cleanup();
		await account.runtime.close();
	}
});

test("the page leads into the app when something else has opened the Account", async () => {
	navigate.mockClear();
	const account = await openAccounts("mine");
	await account.lock();
	account.render(<LoginPage returnTo="/team" />);
	await account.settled();
	screen.getByTestId("unlock-submit");
	expect(navigate).not.toHaveBeenCalled();
	await account.unlock();
	expect(navigate.mock.calls).toEqual([[{ href: "/team", replace: true }]]);
	// The page stays until the next one is there.
	screen.getByTestId("unlock-submit");
	await account.runtime.close();
});

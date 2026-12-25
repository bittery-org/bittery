import { afterEach, expect, mock, test } from "bun:test";
import {
	cleanup,
	fireEvent,
	openAccounts,
	screen,
} from "../testing/open-account";

const { ItemsProvider } = await import("../items/items-provider");
const { AccountMenu } = await import("./account-menu");
const { LeavingProvider, useChangeLoss } = await import("./leaving");
const { PlatformProvider } = await import("../platform");

afterEach(cleanup);

/** A form in which somebody has changed something. */
function Form() {
	useChangeLoss("Bakery");
	return null;
}

test("whoever adds an Account is asked about unsaved changes, and goes there once", async () => {
	const account = await openAccounts("mine");
	Object.assign(account.runtime, { readCurrentUser: async () => ({}) });
	const onAddAccount = mock(() => {});
	account.render(
		<PlatformProvider platform={{ onAddAccount, onLogOut() {} } as never}>
			<ItemsProvider>
				<LeavingProvider>
					<Form />
					<AccountMenu />
				</LeavingProvider>
			</ItemsProvider>
		</PlatformProvider>,
	);
	const add = async () => {
		fireEvent.click(screen.getByTestId("user-menu"));
		await account.settled();
		fireEvent.click(screen.getByTestId("add-account"));
		await account.settled();
	};
	await add();
	expect(screen.getByTestId("loss-question").textContent).toContain("Bakery");
	expect(onAddAccount).not.toHaveBeenCalled();
	fireEvent.click(screen.getByText("Keep editing"));
	await account.settled();
	expect(onAddAccount).not.toHaveBeenCalled();

	await add();
	fireEvent.click(screen.getByText("Discard"));
	await account.settled();
	expect(onAddAccount).toHaveBeenCalledTimes(1);
	await account.runtime.close();
});

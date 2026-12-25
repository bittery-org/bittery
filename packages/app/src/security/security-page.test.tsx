import { afterEach, expect, mock, test } from "bun:test";
import { cleanup, screen } from "@testing-library/react";
import { login, openAccounts, vault } from "../testing/open-account";

const { ItemsProvider, useItems } = await import("../items/items-provider");
const reports = await import("./password-reports");
mock.module("./password-reports", () => ({
	...reports,
	usePasswordReport: () => {
		const { items } = useItems();
		return {
			total: items.length,
			toDo: items.length,
			groups: [{ problem: "same", items, isAlsoWeak: false }],
		};
	},
}));
const leaks = await import("./leak-check");
mock.module("./leak-check", () => ({
	...leaks,
	useLeakCheck: () => ({ isComplete: false }),
	LeakQuestion: () => null,
	LeakState: () => null,
}));
const { SecurityPage } = await import("./security-page");
const { FrameContext } = await import("../frame/frame-context");
const { PlatformProvider } = await import("../platform");

afterEach(cleanup);

async function show(count: number) {
	const account = await openAccounts("mine");
	const items = Array.from({ length: count }, (_, index) =>
		login(`Bakery ${index}`, "Home"),
	);
	await account.show([vault("Home")], items);
	account.render(
		<ItemsProvider>
			<FrameContext.Provider
				value={{ focusSearch() {}, newVault() {}, invite() {} }}
			>
				<PlatformProvider
					platform={{ serverUrl: "https://a.example" } as never}
				>
					<SecurityPage />
				</PlatformProvider>
			</FrameContext.Provider>
		</ItemsProvider>,
	);
	await account.settled();
	return account;
}

test("of thousands of equal passwords only the rows that are near are drawn", async () => {
	const account = await show(2000);
	expect(screen.getAllByTestId("password-row").length).toBeLessThan(100);
	expect(account.sent("madePasswords").length).toBeLessThan(3);
	await account.runtime.close();
});

test('a single password is no "all 1"', async () => {
	const account = await show(1);
	expect(document.body.textContent).toContain("You should change one password");
	expect(document.body.textContent).not.toContain("all 1");
	await account.runtime.close();
});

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

test("of thousands of equal passwords only the rows that are near are drawn", async () => {
	const account = await openAccounts("mine");
	const items = Array.from({ length: 2000 }, (_, index) =>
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
	expect(screen.getAllByTestId("password-row").length).toBeLessThan(100);
	expect(account.sent("madePasswords").length).toBeLessThan(3);
	await account.runtime.close();
});

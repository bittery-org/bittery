import { afterEach, expect, test } from "bun:test";
import {
	cleanup,
	fireEvent,
	login,
	openAccounts,
	page,
	screen,
	vault,
} from "../testing/open-account";

const { ItemsProvider, useItems } = await import("./items-provider");
const { ItemActionsProvider } = await import("./item-actions");
const { useItemCards } = await import("./item-card");
const { LeavingProvider } = await import("../frame/leaving");
const { PlatformProvider } = await import("../platform");
const { VaultKeyTalkProvider } = await import("../vaults/vault-key-talk");
const { PasswordReportProvider } = await import("../security/password-reports");
afterEach(cleanup);

// The address says which one is open.
page.search = { itemId: "Bakery" };

function Card() {
	const { listedItems } = useItems();
	const { cardOf } = useItemCards();
	const [item] = listedItems;
	return item ? <div>{cardOf(item)?.content}</div> : null;
}

/** The open card of one Item. */
async function show(item: object) {
	const account = await openAccounts("mine");
	await account.show([vault("Home")], [item as ReturnType<typeof login>]);
	account.render(
		<PlatformProvider platform={{} as never}>
			<ItemsProvider>
				<LeavingProvider>
					<VaultKeyTalkProvider>
						<ItemActionsProvider>
							<PasswordReportProvider>
								<Card />
							</PasswordReportProvider>
						</ItemActionsProvider>
					</VaultKeyTalkProvider>
				</LeavingProvider>
			</ItemsProvider>
		</PlatformProvider>,
	);
	return account;
}
const names = () =>
	screen
		.getAllByRole("button")
		.map((it) => it.getAttribute("aria-label") ?? it.textContent);
const click = (name: string) =>
	fireEvent.click(screen.getByRole("button", { name }));

test("an earlier password can be read although there is none any more", async () => {
	const account = await show(
		login("Bakery", "Home", {
			username: "ada",
			passwordHistory: [
				{ password: "of last year", changedAt: "2025-05-01T10:00:00Z" },
			],
		}),
	);
	expect(document.body.textContent).not.toContain("of last year");
	click("Show 1 earlier password");
	expect(document.body.textContent).toContain("of last year");
	expect(names()).toContain("Restore: until May 1, 2025");
	click("Hide");
	expect(document.body.textContent).not.toContain("of last year");
	await account.runtime.close();
});

test("the switch at a secret shows this one and no other", async () => {
	const card = await show({
		...login("Bakery", "Home"),
		data: {
			category: "credit-card",
			data: {
				title: "Bakery",
				cardNumber: "4111222233334444",
				cvv: "123",
				pin: "9876",
			},
		},
	});
	const text = () => document.body.textContent;
	click("Show Card number");
	expect(text()).toContain("4111 2222 3333 4444");
	expect(text()).not.toContain("123");
	expect(text()).not.toContain("9876");
	click("Show PIN");
	expect(text()).toContain("9876");
	click("Hide Card number");
	expect(text()).not.toContain("2222");
	expect(text()).toContain("9876");
	await card.runtime.close();
});

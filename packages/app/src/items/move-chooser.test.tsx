import { afterEach, expect, test } from "bun:test";
import { cleanup, fireEvent, screen } from "@testing-library/react";
import { useRef } from "react";
import { login, openAccounts, vault } from "../testing/open-account";

const { ItemsProvider, useItems } = await import("./items-provider");
const { ItemActionsProvider } = await import("./item-actions");
const { MoveChooser } = await import("./move-chooser");
const { LeavingProvider } = await import("../frame/leaving");
const { VaultKeyTalkProvider } = await import("../vaults/vault-key-talk");

afterEach(cleanup);

function OpenChooser() {
	const [item] = useItems().items;
	const at = useRef<HTMLElement>(null);
	return item && <MoveChooser item={item} isOpen onChange={() => {}} at={at} />;
}

/** Both Accounts are in the shared Vault "Club", and "Bakery" goes to one of them. */
async function chosen(which: 0 | 1) {
	const account = await openAccounts("mine", "other");
	await account.show([vault("Home"), vault("Club")], [login("Bakery", "Home")]);
	account.render(
		<ItemsProvider>
			<LeavingProvider>
				<VaultKeyTalkProvider>
					<ItemActionsProvider>
						<OpenChooser />
					</ItemActionsProvider>
				</VaultKeyTalkProvider>
			</LeavingProvider>
		</ItemsProvider>,
	);
	await account.settled();
	const { keyRotationDue: _, ...club } = vault("Club");
	account.transport.publish({
		type: "writableVaultCatalog",
		value: {
			revision: "1",
			vaults: ["mine", "other"].map((accountId) => ({ ...club, accountId })),
		},
	});
	await account.settled();
	const options = screen.getAllByRole("option", { name: /Club/ });
	expect(options).toHaveLength(2);
	fireEvent.click(options[which] as HTMLElement);
	await account.settled();
	const sent = {
		moves: account.sent("moveItem"),
		copies: account.sent("moveItemToAccount"),
	};
	await account.runtime.close();
	return sent;
}

test("a Vault that two Accounts share is two places", async () => {
	const own = await chosen(0);
	expect(own.moves).toMatchObject([{ targetVaultId: "Club" }]);
	expect(own.copies).toEqual([]);
	cleanup();
	const others = await chosen(1);
	expect(others.moves).toEqual([]);
	expect(others.copies).toMatchObject([
		{ targetAccountId: "other", targetVaultId: "Club" },
	]);
});

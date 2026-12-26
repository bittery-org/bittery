import { afterEach, expect, test } from "bun:test";
import { Dialog } from "@bittery/ui";
import { waitFor } from "@testing-library/react";
import { useState } from "react";
import {
	cleanup,
	fireEvent,
	openAccounts,
	screen,
	vault,
} from "../testing/open-account";

const { ItemsProvider, useItems } = await import("../items/items-provider");
const { EditVaultDialog } = await import("./edit-vault-dialog");

afterEach(cleanup);

function Page() {
	const home = useItems().vaultById.get("Home");
	const [isOpen, setIsOpen] = useState(true);
	return (
		home && (
			<>
				<button type="button" onClick={() => setIsOpen(true)}>
					Change it
				</button>
				<Dialog open={isOpen}>
					<EditVaultDialog vault={home} onClose={() => setIsOpen(false)} />
				</Dialog>
			</>
		)
	);
}

test("only what this person changes is sent, whatever others change meanwhile", async () => {
	const account = await openAccounts("mine");
	await account.show([vault("Home")], []);
	account.render(
		<ItemsProvider>
			<Page />
		</ItemsProvider>,
	);
	await account.settled();
	await account.show(
		[
			vault("Home", {
				name: "Our house",
				imageUrl: "https://home.example.test/house.png",
			}),
		],
		[],
	);
	fireEvent.click(screen.getByRole("radio", { name: "Blue" }));
	fireEvent.click(screen.getByTestId("vault-save-button"));
	await account.settled();
	expect(account.sent("removeVaultImage")).toEqual([]);
	expect(account.sent("updateVault")).toMatchObject([
		{ vaultId: "Home", name: null, color: "blue" },
	]);

	// The next time the form begins with the Vault as it is by then.
	await account.answer({
		type: "succeeded",
		value: { type: "vaultUpdateAccepted" } as never,
	});
	await waitFor(() =>
		expect(screen.queryByTestId("edit-vault-dialog")).toBeNull(),
	);
	fireEvent.click(screen.getByText("Change it"));
	await account.settled();
	expect(
		(document.getElementById("vault-name") as HTMLInputElement).value,
	).toBe("Our house");
	await account.runtime.close();
});

import { afterEach, expect, mock, test } from "bun:test";
import { cleanup, fireEvent, screen } from "@testing-library/react";
import { login, openAccounts, vault } from "../testing/open-account";

const messages: string[] = [];
const say = Object.assign((text: string) => messages.push(text), {
	error: (text: string) => messages.push(text),
});
mock.module("../frame/messages", () => ({ useToast: () => say }));
const { DeleteVaultQuestion } = await import("./delete-vault-question");
const { ItemsProvider } = await import("../items/items-provider");

afterEach(cleanup);

test("the question names everything that goes, also what lies in the Trash", async () => {
	for (const [items, trashed, people, said] of [
		[0, 0, 1, "It is empty."],
		[0, 0, 3, "It is empty."],
		[1, 0, 1, "1 item is deleted with it."],
		[3, 0, 1, "3 items are deleted with it."],
		[2, 3, 1, "5 items are deleted with it, 3 of them in the trash."],
		[0, 1, 1, "1 item is still in the trash. It is deleted with it."],
		[0, 4, 1, "4 items are still in the trash. They are deleted with it."],
		[
			0,
			4,
			3,
			"4 items are still in the trash. They are deleted with it, for all 3 people.",
		],
	] as const) {
		const account = await openAccounts("mine");
		await account.show([vault("Home")], []);
		account.render(
			<ItemsProvider>
				<DeleteVaultQuestion
					vault={{ id: "Home", name: "Home", accountId: "mine" } as never}
					people={people}
					isOpen
					onClose={() => {}}
				/>
			</ItemsProvider>,
		);
		await account.settled();
		// Nobody is asked before Core has counted.
		expect(screen.queryByTestId("delete-vault-question")).toBeNull();
		expect(account.sent("countVaultItems")).toMatchObject([
			{ accountId: "mine", vaultId: "Home" },
		]);
		await account.answer({
			type: "succeeded",
			value: { type: "vaultItemsCounted", items, trashed },
		});
		expect(screen.getByTestId("delete-vault-question").textContent).toContain(
			said,
		);
		// Only what the person has read goes.
		fireEvent.click(screen.getByTestId("delete-vault-confirm"));
		await account.settled();
		expect(account.sent("deleteVault")).toMatchObject([
			{ accountId: "mine", vaultId: "Home", items, trashed },
		]);
		cleanup();
		await account.runtime.close();
	}
});

test("the question counts again when something comes into the Vault, and says only that it will be deleted", async () => {
	const account = await openAccounts("mine");
	await account.show([vault("Home")], []);
	account.render(
		<ItemsProvider>
			<DeleteVaultQuestion
				vault={{ id: "Home", name: "Home", accountId: "mine" } as never}
				people={2}
				isOpen
				onClose={() => {}}
			/>
		</ItemsProvider>,
	);
	const count = (items: number) =>
		account.answer({
			type: "succeeded",
			value: { type: "vaultItemsCounted", items, trashed: 0 },
		});
	const said = () => screen.getByTestId("delete-vault-question").textContent;
	await count(0);
	expect(said()).toContain("It is empty.");

	await account.show([vault("Home")], [login("Bakery", "Home")]);
	expect(account.sent("countVaultItems")).toHaveLength(2);
	await count(1);
	expect(said()).toContain("1 item is deleted with it");

	fireEvent.click(screen.getByTestId("delete-vault-confirm"));
	await account.settled();
	await account.answer({
		type: "succeeded",
		value: { type: "vaultDeletionAccepted" } as never,
	});
	await account.settled();
	expect(messages).toEqual(["The vault Home will be deleted"]);
	await account.runtime.close();
});

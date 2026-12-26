import { afterEach, expect, test } from "bun:test";
import { cleanup, fireEvent, screen } from "@testing-library/react";
import { openAccounts, vault } from "../testing/open-account";

const { DeleteVaultQuestion } = await import("./delete-vault-question");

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
			<DeleteVaultQuestion
				vault={{ id: "Home", name: "Home", accountId: "mine" } as never}
				people={people}
				isOpen
				onClose={() => {}}
			/>,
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

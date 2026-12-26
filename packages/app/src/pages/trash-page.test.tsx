import { afterEach, expect, test } from "bun:test";
import { cleanup, fireEvent, screen } from "@testing-library/react";
import { login, openAccounts, vault } from "../testing/open-account";

const { ItemsProvider } = await import("../items/items-provider");
const { ItemActionsProvider } = await import("../items/item-actions");
const { LeavingProvider } = await import("../frame/leaving");
const { VaultKeyTalkProvider } = await import("../vaults/vault-key-talk");
const { PlatformProvider } = await import("../platform");
const { TrashPage } = await import("./trash-page");

afterEach(cleanup);

const trashed = (itemId: string, vaultId: string) => ({
	...login(itemId, vaultId),
	deletedAt: "2026-01-01",
});

/** "Office" belongs to others, and this person only reads it. */
async function openTrash(items: ReturnType<typeof trashed>[]) {
	const account = await openAccounts("mine");
	await account.show(
		[vault("Home"), vault("Office", { role: "read-only" })],
		items,
	);
	account.render(
		<PlatformProvider
			platform={{ serverUrl: "https://mine.example.test" } as never}
		>
			<ItemsProvider>
				<LeavingProvider>
					<VaultKeyTalkProvider>
						<ItemActionsProvider>
							<TrashPage />
						</ItemActionsProvider>
					</VaultKeyTalkProvider>
				</LeavingProvider>
			</ItemsProvider>
		</PlatformProvider>,
	);
	await account.settled();
	await account.answerNoDraft();
	return account;
}

const deleted = (account: Awaited<ReturnType<typeof openAccounts>>) =>
	account.sent("permanentlyDeleteItem").map(({ itemId }) => itemId);
const accepted = {
	type: "succeeded" as const,
	value: {
		type: "accepted" as const,
		operationId: "operation",
		itemId: "item",
		replicaRevision: "2",
	},
};

test("emptying takes what the person may delete, and says what stays", async () => {
	const account = await openTrash([
		trashed("Bakery", "Home"),
		trashed("Cinema", "Home"),
		trashed("Drugstore", "Office"),
	]);
	expect(screen.getAllByTestId("trash-row")).toHaveLength(3);
	expect(screen.getAllByTestId("trash-restore-button")).toHaveLength(2);
	expect(screen.getAllByTestId("trash-delete-button")).toHaveLength(2);

	fireEvent.click(screen.getByTestId("empty-trash-button"));
	const question = screen.getByTestId("delete-for-good-question");
	expect(question.textContent).toContain("2 items");
	expect(question.textContent).toContain(
		"One stays, because you can only read its vault.",
	);
	fireEvent.click(screen.getByText("Delete for good"));
	await account.settled();
	// The first one fails, and the other one goes all the same.
	await account.answer({
		type: "failed",
		value: { code: "INVARIANT_VIOLATION", message: "refused" },
	});
	await account.answer(accepted);
	expect(deleted(account).sort()).toEqual(["Bakery", "Cinema"]);
	expect(screen.queryByTestId("delete-for-good-question")).toBeNull();
	await account.runtime.close();
});

test("whoever may delete nothing is not asked to", async () => {
	const account = await openTrash([trashed("Drugstore", "Office")]);
	screen.getByTestId("trash-row");
	expect(screen.queryByTestId("empty-trash-button")).toBeNull();
	expect(screen.queryByTestId("trash-delete-button")).toBeNull();
	await account.runtime.close();
});

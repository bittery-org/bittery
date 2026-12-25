import { afterEach, expect, test } from "bun:test";
import { cleanup, fireEvent, screen } from "@testing-library/react";
import { useState } from "react";
import {
	login,
	navigate,
	openAccounts,
	page,
	vault,
} from "../testing/open-account";

const { ItemsProvider, useItems } = await import("./items-provider");
const { ItemActionsProvider, useItemActions } = await import("./item-actions");
const { ItemList } = await import("./item-list");
const { LeavingProvider, useLeave } = await import("../frame/leaving");
const { FrameContext } = await import("../frame/frame-context");
const { PlatformProvider } = await import("../platform");
const { VaultKeyTalkProvider } = await import("../vaults/vault-key-talk");

afterEach(() => {
	cleanup();
	page.search = {};
	page.params = {};
	navigate.mockClear();
});

function Page() {
	const { listedItems } = useItems();
	const { create } = useItemActions();
	const leave = useLeave();
	const [isHere, setIsHere] = useState(true);
	if (!isHere) return null;
	return (
		<>
			<button type="button" onClick={() => leave(() => setIsHere(false))}>
				Another account
			</button>
			<button type="button" onClick={() => create()}>
				Something new
			</button>
			<ItemList items={listedItems} where="list" />
		</>
	);
}

type Kept = { place: object; vaultId: string; content: string } | null;

/** The app after an unlock. Core answers with this. */
async function open(draft: Kept, items = [login("Cinema", "Home")]) {
	const account = await openAccounts("mine");
	await account.show([vault("Home"), vault("Office")], items);
	account.render(
		<PlatformProvider
			platform={
				{
					serverUrl: "https://mine.example.test",
					publicApi: () => ({
						meta: { get: async () => ({ capabilities: ["mail"] }) },
					}),
				} as never
			}
		>
			<ItemsProvider>
				<LeavingProvider>
					<VaultKeyTalkProvider>
						<ItemActionsProvider>
							<FrameContext.Provider
								value={{ focusSearch() {}, newVault() {}, invite() {} }}
							>
								<Page />
							</FrameContext.Provider>
						</ItemActionsProvider>
					</VaultKeyTalkProvider>
				</LeavingProvider>
			</ItemsProvider>
		</PlatformProvider>,
	);
	await account.settled();
	expect(account.sent("readDraft")).toHaveLength(1);
	await account.answer({
		type: "succeeded",
		value: { type: "draftRead", draft } as never,
	});
	return account;
}

const field = (id: string) =>
	document.querySelector<HTMLInputElement>(`#${id}`);
const write = (id: string, value: string) =>
	fireEvent.change(field(id) as HTMLInputElement, { target: { value } });
/** What Core was given last, once somebody has paused. */
async function kept(account: Awaited<ReturnType<typeof open>>) {
	await Bun.sleep(1_050);
	await account.settled();
	const { place, vaultId, content } = account.sent("keepDraft").at(-1);
	return { place, vaultId, content };
}

test("a new Item stands there again after a lock, and is given up by closing it", async () => {
	const before = await open(null);
	fireEvent.click(screen.getByText("Something new"));
	await before.settled();
	write("title", "Bakery");
	write("username", "ada");
	const choose = (name: string) =>
		fireEvent.change(screen.getByTestId("file-input"), {
			target: { files: [new File(["x"], name)] },
		});
	choose("contract.pdf");
	screen.getByText("contract.pdf");
	const draft = await kept(before);
	expect(draft.place).toEqual({ type: "new", category: "login" });
	cleanup();
	await before.runtime.close();

	const after = await open(draft);
	await after.settled();
	screen.getByTestId("new-item-dialog");
	expect(field("title")?.value).toBe("Bakery");
	expect(field("username")?.value).toBe("ada");
	const said = "Your files are no longer attached. Choose them again.";
	screen.getByText(said);
	choose("contract.pdf");
	expect(screen.queryByText(said)).toBeNull();
	fireEvent.click(screen.getByText("Cancel"));
	await after.settled();
	fireEvent.click(screen.getByText("Discard"));
	await after.settled();
	expect(after.sent("dropDraft")).toHaveLength(1);
	await after.runtime.close();
});

test("an edit goes on with the Item as it was, and without its Item it becomes a new one", async () => {
	page.search = { itemId: "Cinema" };
	const before = await open(null);
	fireEvent.click(screen.getByTestId("item-edit-button"));
	await before.settled();
	write("title", "Cinema at the park");
	const draft = await kept(before);
	expect(draft.place).toEqual({ type: "item", itemId: "Cinema" });
	cleanup();
	await before.runtime.close();

	const newer = { ...login("Cinema", "Home"), editGuard: { newer: true } };
	const after = await open(draft, [newer as never]);
	await after.settled();
	screen.getByTestId("edit-item-form");
	expect(field("title")?.value).toBe("Cinema at the park");
	fireEvent.submit(screen.getByTestId("edit-item-form"));
	await after.settled();
	// Core finds out that somebody has changed the Item since.
	expect(after.sent("updateItem")[0].guard.contentId).toBe("as it was");
	cleanup();
	await after.runtime.close();

	const gone = await open(draft, []);
	await gone.settled();
	screen.getByTestId("new-item-dialog");
	expect(field("title")?.value).toBe("Cinema at the park");
	await gone.runtime.close();
});

test("an edit whose Item is in another Vault by now goes on where the form can be seen", async () => {
	page.search = { itemId: "Cinema" };
	const before = await open(null);
	fireEvent.click(screen.getByTestId("item-edit-button"));
	await before.settled();
	write("title", "Cinema at the park");
	const draft = await kept(before);
	cleanup();
	await before.runtime.close();

	page.params = { vaultId: "Office" };
	const after = await open(draft, [login("Cinema", "Office")]);
	await after.settled();
	// The form is for the Item as it was, so it does not stand in the list of this Vault.
	expect(navigate.mock.calls.at(-1)?.[0]).toMatchObject({
		to: "/vaults",
		search: { itemId: "Cinema" },
	});
	await after.runtime.close();
});

test("whoever gives an edit up on the way out finds nothing of it later, and a lock is no answer", async () => {
	page.search = { itemId: "Cinema" };
	const account = await open(null);
	fireEvent.click(screen.getByTestId("item-edit-button"));
	await account.settled();
	write("title", "Cinema at the park");
	await kept(account);
	fireEvent.click(screen.getByText("Another account"));
	await account.settled();
	expect(account.sent("dropDraft")).toEqual([]);
	fireEvent.click(screen.getByText("Discard"));
	await account.settled();
	expect(account.sent("dropDraft")).toHaveLength(1);
	cleanup();
	await account.runtime.close();

	const locked = await open(null);
	fireEvent.click(screen.getByTestId("item-edit-button"));
	await locked.settled();
	write("title", "Cinema at the park");
	await kept(locked);
	cleanup();
	await locked.settled();
	expect(locked.sent("dropDraft")).toEqual([]);
	await locked.runtime.close();
});

test("a form that is as it was in the beginning keeps nothing, also not for a moment", async () => {
	page.search = { itemId: "Cinema" };
	const account = await open(null);
	fireEvent.click(screen.getByTestId("item-edit-button"));
	await account.settled();
	write("title", "Cinema at the park");
	await kept(account);
	write("title", "Cinema");
	await account.settled();
	expect(account.sent("dropDraft")).toHaveLength(1);
	await account.runtime.close();
});

const noHelp = {
	type: "failed" as const,
	value: { code: "ACCOUNT_LOCKED" as const, message: "" },
};
/** Core has taken "Bakery", and its file is on the way. */
async function sendNew() {
	const account = await open(null);
	fireEvent.click(screen.getByText("Something new"));
	await account.settled();
	write("title", "Bakery");
	fireEvent.change(screen.getByTestId("file-input"), {
		target: { files: [new File(["x"], "contract.pdf")] },
	});
	fireEvent.submit(screen.getByTestId("new-item-form"));
	await account.settled();
	const next = () => account.transport.pendingRequests()[0]?.request.type;
	while (next() !== "createItem") await account.answer(noHelp);
	await account.answer({
		type: "succeeded",
		value: {
			type: "accepted",
			operationId: "operation",
			itemId: "bakery",
			replicaRevision: "2",
		},
	});
	// It lets go of what it has kept, and then the file is next.
	await account.answer(noHelp);
	return account;
}

test("nothing is kept of a new Item that is saved, and its file names the Vault that it is for", async () => {
	const account = await sendNew();
	expect(account.sent("dropDraft")).toHaveLength(1);
	expect(account.sent("uploadAttachment")).toMatchObject([
		{ itemId: "bakery", vaultId: "Home" },
	]);
	await account.runtime.close();
});

test("a new Item that the Server refuses closes the form, and nothing says that it is saved", async () => {
	for (const code of ["NOT_APPLIED", "AUTHORITY_MISSING"] as const) {
		const account = await sendNew();
		const refused = { type: "failed" as const, value: { code, message: "" } };
		await account.answer({
			...refused,
			value: { code: "CONNECTION_REQUIRED", message: "" },
		});
		screen.getByTestId("files-left");
		fireEvent.click(screen.getByText("Send again"));
		await account.settled();
		await account.answer(refused);
		await account.settled();
		expect(screen.queryByTestId("files-left")).toBeNull();
		expect(screen.queryByTestId("new-item-form")).toBeNull();
		cleanup();
		await account.runtime.close();
	}
});

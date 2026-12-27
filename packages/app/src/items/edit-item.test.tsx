import { afterEach, expect, test } from "bun:test";
import { cleanup, fireEvent, screen } from "@testing-library/react";
import { useState } from "react";
import { login, openAccounts, page, vault } from "../testing/open-account";

const { ItemsProvider, useItems } = await import("./items-provider");
const { ItemActionsProvider } = await import("./item-actions");
const { ItemList } = await import("./item-list");
const { useSorting } = await import("./sorting");
const { LeavingProvider } = await import("../frame/leaving");
const { FrameContext } = await import("../frame/frame-context");
const { PlatformProvider } = await import("../platform");
const { VaultKeyTalkProvider } = await import("../vaults/vault-key-talk");

afterEach(() => {
	cleanup();
	page.search = {};
});

function List() {
	const { listedItems, items, vaults } = useItems();
	const counts = { items: items.length, vaults: vaults.length };
	const [sorting, setSorting] = useSorting("list", counts);
	const [isThere, setIsThere] = useState(true);
	return (
		<>
			<button type="button" onClick={() => setIsThere(!isThere)}>
				Another page
			</button>
			<button
				type="button"
				onClick={() => setSorting(sorting === "name" ? "vault" : "name")}
			>
				Another order
			</button>
			{isThere && <ItemList items={listedItems} where="list" />}
		</>
	);
}

const items = [
	login("Bakery", "Home"),
	login("Cinema", "Home"),
	login("Drugstore", "Office"),
	login("Eyewear", "Office"),
	login("Flowers", "Office"),
];

/** "Cinema" is open, and this button of it was pressed. */
async function openForm(
	button: string | null = "item-edit-button",
	shown = items,
	serverUrl = "https://mine.example.test",
) {
	const account = await openAccounts("mine", "other");
	for (const id of ["mine", "other"])
		await account.show([vault("Home"), vault("Office")], shown, id);
	page.search = { itemId: "Cinema" };
	account.render(
		<PlatformProvider
			platform={
				{
					serverUrl,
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
								value={{
									focusSearch() {},
									newVault() {},
									invite() {},
								}}
							>
								<List />
							</FrameContext.Provider>
						</ItemActionsProvider>
					</VaultKeyTalkProvider>
				</LeavingProvider>
			</ItemsProvider>
		</PlatformProvider>,
	);
	await account.settled();
	await account.answerNoDraft();
	if (button) fireEvent.click(screen.getByTestId(button));
	await account.settled();
	return account;
}

test("an Item on this computer offers no link that the recipient cannot open", async () => {
	const account = await openForm(null, items, "http://127.0.0.1:0");
	expect(screen.getByTestId("item-edit-button")).toBeTruthy();
	expect(screen.queryByTestId("item-share-button")).toBeNull();
	await account.runtime.close();
});

const title = () => document.querySelector<HTMLInputElement>("#title");
const writeTitle = (text: string) =>
	fireEvent.change(title() as HTMLInputElement, { target: { value: text } });
const save = async (account: Awaited<ReturnType<typeof openAccounts>>) => {
	fireEvent.submit(screen.getByTestId("edit-item-form"));
	await account.settled();
};

test("what somebody writes stays when the list gets another order, and leaving still asks", async () => {
	const account = await openForm();
	writeTitle("Cinema at the park");
	for (const _ of ["vault", "name"]) {
		fireEvent.click(screen.getByText("Another order"));
		await account.settled();
		expect(title()?.value).toBe("Cinema at the park");
	}
	const leaving = page.leaves?.({
		action: "PUSH",
		currentLocation: { pathname: "/vaults" },
		nextLocation: { pathname: "/vaults/Office" },
	});
	await account.settled();
	const question = screen.getByTestId("loss-question");
	expect(question.textContent).toContain("Cinema");
	fireEvent.click(screen.getByText("Discard"));
	expect(await leaving).toBe(false);
	await account.runtime.close();
});

test("leaving asks also while the row of the form is not there", async () => {
	const account = await openForm();
	writeTitle("Cinema at the park");
	fireEvent.click(screen.getByText("Another page"));
	expect(title() === null).toBe(true);
	const asked = page.leaves?.({
		action: "PUSH",
		currentLocation: { pathname: "/vaults" },
		nextLocation: { pathname: "/vaults/Office" },
	});
	await account.settled();
	screen.getByTestId("loss-question");
	fireEvent.click(screen.getByText("Keep editing"));
	expect(await asked).toBe(true);
	fireEvent.click(screen.getByText("Another page"));
	expect(title()?.value).toBe("Cinema at the park");
	await account.runtime.close();
});

test("a Vault that is gone is said at its field, and nothing is sent", async () => {
	const account = await openForm();
	writeTitle("Cinema at the park");
	fireEvent.click(screen.getByTestId("vault-field"));
	await account.settled();
	fireEvent.click(screen.getByRole("option", { name: /Office/ }));
	await account.settled();
	await account.show([vault("Home")], items.slice(0, 2));
	await save(account);
	expect(screen.getByTestId("edit-item-form").textContent).toContain(
		"Choose a vault.",
	);
	expect(title()?.value).toBe("Cinema at the park");
	expect(account.sent("updateItem")).toEqual([]);
	expect(account.sent("moveItem")).toEqual([]);
	await account.runtime.close();
});

test("a file whose Item did not get to the chosen Vault reaches no other one", async () => {
	const accepted = {
		type: "succeeded" as const,
		value: {
			type: "accepted" as const,
			operationId: "operation",
			itemId: "Cinema",
			replicaRevision: "2",
		},
	};
	const without = (code: "NOT_APPLIED" | "CONNECTION_REQUIRED") => ({
		type: "failed" as const,
		value: { code, message: "" },
	});
	for (const code of ["NOT_APPLIED", "CONNECTION_REQUIRED"] as const) {
		const account = await openForm();
		writeTitle("Only for me");
		fireEvent.click(screen.getByTestId("vault-field"));
		await account.settled();
		fireEvent.click(screen.getByRole("option", { name: /Office/ }));
		fireEvent.change(screen.getByTestId("file-input"), {
			target: { files: [new File(["x"], "contract.pdf")] },
		});
		await account.settled();
		await save(account);
		await account.answer(accepted);
		await account.answer(without(code));
		if (code === "CONNECTION_REQUIRED") {
			// The list still has the Item where it was: meanwhile the Server has refused the move.
			screen.getByTestId("edit-item-form");
			await save(account);
		}
		expect(screen.queryByTestId("edit-item-form")).toBeNull();
		const [edit, ...more] = account.sent("updateItem");
		expect(edit.targetVaultId).toBe("Office");
		expect(more).toEqual([]);
		const uploads = account.sent("uploadAttachment");
		expect(uploads.map(({ vaultId }) => vaultId)).toEqual(["Office"]);
		cleanup();
		await account.runtime.close();
	}
});

test("nothing can be changed while it is saved", async () => {
	const account = await openForm();
	writeTitle("Cinema at the park");
	await save(account);
	writeTitle("Written too late");
	await account.settled();
	expect(title()?.value).toBe("Cinema at the park");
	expect(title()?.closest("[inert]") !== null).toBe(true);
	await save(account);
	const sent = account.transport.pendingRequests();
	expect(sent.length).toBe(1);
	await account.answer({
		type: "failed",
		value: { code: "STORAGE_UNAVAILABLE", message: "full" },
	});
	writeTitle("Another try");
	expect(title()?.value).toBe("Another try");
	expect(title()?.closest("[inert]") === null).toBe(true);
	await account.runtime.close();
});

test("what somebody writes for a link stays when the list gets another order", async () => {
	const account = await openForm("item-share-button");
	fireEvent.click(screen.getByRole("radio", { name: "Only certain people" }));
	fireEvent.click(screen.getByRole("radio", { name: "30 days" }));
	const field = () => screen.getByTestId<HTMLInputElement>("share-email");
	fireEvent.change(field(), { target: { value: "ada@example.test" } });
	fireEvent.keyDown(field(), { key: "Enter" });
	fireEvent.change(field(), { target: { value: "berta@exam" } });
	for (const _ of ["vault", "name"]) {
		fireEvent.click(screen.getByText("Another order"));
		await account.settled();
		screen.getByText("ada@example.test");
		expect(field().value).toBe("berta@exam");
		expect(
			screen
				.getByRole("radio", { name: "30 days" })
				.getAttribute("aria-checked"),
		).toBe("true");
	}
	await account.runtime.close();
});

test("the field for the state stays while somebody empties it to write it anew", async () => {
	const address = (id: string, state: string) => ({
		id,
		street: "Road 1",
		zip: "12345",
		city: "Springfield",
		state,
		country: "",
	});
	const person = {
		...login("Cinema", "Home"),
		data: {
			category: "identity",
			data: {
				title: "Cinema",
				addresses: [address("one", "Bavaria"), address("two", "")],
			},
		},
	} as unknown as ReturnType<typeof login>;
	const account = await openForm("item-edit-button", [person]);
	const states = () => screen.queryAllByLabelText<HTMLInputElement>("State");
	expect(states().map(({ value }) => value)).toEqual(["Bavaria"]);
	for (const value of ["", "Hesse"]) {
		fireEvent.change(states()[0] as HTMLInputElement, { target: { value } });
		expect(states().map((field) => field.value)).toEqual([value]);
	}
	await save(account);
	expect(account.sent("updateItem")[0].draft.data.addresses).toEqual([
		address("one", "Hesse"),
		address("two", ""),
	]);
	await account.runtime.close();
});

test("what a colleague has written since is not overwritten by a second try for a file", async () => {
	const account = await openForm();
	const inOffice = (contentId: string, password: string) => ({
		...login("Cinema", "Office", { password }),
		editGuard: { contentId, itemId: "Cinema", vaultId: "Office" },
	});
	const show = (item: ReturnType<typeof login>) =>
		account.show(
			[vault("Home"), vault("Office")],
			items.map((each) => (each.itemId === "Cinema" ? item : each)),
		);
	fireEvent.click(screen.getByTestId("vault-field"));
	await account.settled();
	fireEvent.click(screen.getByRole("option", { name: /Office/ }));
	fireEvent.change(screen.getByTestId("file-input"), {
		target: { files: [new File(["x"], "contract.pdf")] },
	});
	writeTitle("Cinema, ours");
	await account.settled();
	await save(account);
	// Core shows what it has accepted, and then it answers.
	await show(inOffice("as I saved it", "mine"));
	await account.answer({
		type: "succeeded",
		value: {
			type: "accepted",
			operationId: "operation",
			itemId: "Cinema",
			replicaRevision: "2",
		},
	});
	await account.answer({
		type: "failed",
		value: { code: "CONNECTION_REQUIRED", message: "" },
	});
	await show(inOffice("of a colleague", "a new one"));
	writeTitle("Cinema, ours too");
	await save(account);
	const [, again] = account.sent("updateItem");
	expect(again).toMatchObject({
		guard: { contentId: "as I saved it", vaultId: "Office" },
		draft: { data: { title: "Cinema, ours too" } },
	});
	await account.runtime.close();
});

test("a link that arrives after somebody went to another Account is not shown there", async () => {
	const account = await openForm("item-share-button");
	fireEvent.click(screen.getByTestId("share-create-button"));
	await account.settled();
	expect(account.sent("createShare")).toHaveLength(1);
	await account.select("other");
	await account.answer({
		type: "succeeded",
		value: {
			type: "shareLinkCreated",
			accountId: "mine",
			itemId: "Cinema",
			link: {
				shareUrl: "https://share.test/mine#key",
				expiresAt: "2099-01-01T00:00:00Z",
			},
		},
	});
	// The Item has the same id in both.
	expect(document.body.textContent).not.toContain("share.test/mine");
	const [share] = screen.queryAllByTestId("item-share-button");
	if (share) fireEvent.click(share);
	await account.settled();
	screen.getByTestId("share-form");
	expect(document.body.textContent).not.toContain("share.test/mine");
	await account.runtime.close();
});

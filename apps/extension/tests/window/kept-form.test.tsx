import { afterEach, expect, mock, test } from "bun:test";
import { ItemsProvider, PlatformProvider } from "@bittery/app/for-extension";
import {
	cleanup,
	fireEvent,
	login,
	openAccounts,
	screen,
	vault,
} from "@bittery/app/testing";
import { WindowContext } from "../../src/window/app";

const page = await import("../../src/window/page");
mock.module("../../src/window/page", () => ({
	...page,
	usePageBelow: () => null,
}));
// The list has a test of its own.
mock.module("../../src/window/home", () => ({
	Home: ({ onNew, onEdit }: { onNew(): void; onEdit(item: unknown): void }) => {
		const { listedItems } = useItems();
		return (
			<>
				<button type="button" onClick={() => onNew()}>
					New
				</button>
				<button type="button" onClick={() => onEdit(listedItems[0])}>
					Change
				</button>
			</>
		);
	},
}));
const { useItems } = await import("@bittery/app/for-extension");
const { Inside } = await import("../../src/window/inside");

afterEach(cleanup);

type Kept = { place: object; vaultId: string; content: string } | null;

/** Somebody opens the window. Core answers with this. */
async function open(draft: Kept) {
	const account = await openAccounts("home");
	const nothing = () => {};
	account.render(
		<PlatformProvider
			platform={{
				serverUrl: "https://home.example.test",
				onNewAddress: nothing,
				publicApi: () => {
					throw new Error("nobody asks the Server");
				},
				invitationUrl: String,
				openFile: async () => {},
				onLogOut: nothing,
			}}
		>
			<WindowContext.Provider
				value={{
					request: async () => ({
						json: JSON.stringify({
							value: { type: "loginEditor", data: { title: "Bakery" } },
						}),
					}),
				}}
			>
				<ItemsProvider>
					<Inside name="Mira" onAddAccount={nothing} />
				</ItemsProvider>
			</WindowContext.Provider>
		</PlatformProvider>,
	);
	await account.show([vault("Private")], [login("Bakery", "Private")]);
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

/** A click beside the window closes it, right after the last letter. */
async function closeWindow(account: Awaited<ReturnType<typeof open>>) {
	await Bun.sleep(0);
	await account.settled();
	const { place, vaultId, content } = account.sent("keepDraft").at(-1);
	cleanup();
	await account.runtime.close();
	return { place, vaultId, content };
}

test("a new login stands there again when the window opens, and is given up by closing it", async () => {
	const before = await open(null);
	fireEvent.click(screen.getByText("New"));
	await before.settled();
	write("title", "Cinema");
	write("username", "mira");
	const draft = await closeWindow(before);
	expect(draft.place).toEqual({ type: "new", category: "login" });

	const after = await open(draft);
	screen.getByTestId("window-new-login");
	expect(field("title")?.value).toBe("Cinema");
	expect(field("username")?.value).toBe("mira");
	fireEvent.click(screen.getByText("Cancel"));
	await after.settled();
	fireEvent.click(screen.getByText("Discard"));
	await after.settled();
	expect(after.sent("dropDraft")).toHaveLength(1);
	screen.getByText("New");
	await after.runtime.close();
});

test("a change goes on with the login as it was", async () => {
	const before = await open(null);
	fireEvent.click(screen.getByText("Change"));
	await before.settled();
	write("username", "mira");
	const draft = await closeWindow(before);
	expect(draft.place).toEqual({ type: "item", itemId: "Bakery" });

	const after = await open(draft);
	expect(field("username")?.value).toBe("mira");
	fireEvent.submit(screen.getByTestId("window-edit-login"));
	await after.settled();
	expect(after.sent("updateItem")[0].guard.contentId).toBe("as it was");
	await after.answer({
		type: "succeeded",
		value: {
			type: "accepted",
			operationId: "operation",
			itemId: "Bakery",
			replicaRevision: "2",
		},
	});
	expect(after.sent("dropDraft").length).toBeGreaterThan(0);
	await after.runtime.close();
});

test("nobody deletes what they have just written without a question", async () => {
	const account = await open(null);
	fireEvent.click(screen.getByText("Change"));
	await account.settled();
	write("username", "mira");
	fireEvent.click(screen.getByText("Delete"));
	await account.settled();
	expect(account.sent("trashItem")).toEqual([]);
	fireEvent.click(screen.getByText("Keep editing"));
	await account.settled();
	expect(field("username")?.value).toBe("mira");

	fireEvent.click(screen.getByText("Delete"));
	await account.settled();
	fireEvent.click(screen.getByText("Discard"));
	await account.settled();
	expect(account.sent("trashItem")).toHaveLength(1);
	// One click is one deletion.
	expect(screen.getByText("Delete").closest("button")?.disabled).toBe(true);
	await account.runtime.close();
});

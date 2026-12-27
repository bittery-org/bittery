import { afterEach, expect, mock, test } from "bun:test";
import {
	act,
	cleanup,
	fireEvent,
	renderHook,
	screen,
} from "@testing-library/react";
import { useRef } from "react";
import {
	login,
	navigate,
	openAccounts,
	page,
	vault,
} from "../testing/open-account";

const { ItemsProvider } = await import("../items/items-provider");
const { ItemActionsProvider } = await import("../items/item-actions");
const { SearchLine } = await import("../frame/search-line");
const { SearchResults } = await import("./search-results");
const { LeavingProvider } = await import("../frame/leaving");
const { FrameContext } = await import("../frame/frame-context");
const { PlatformProvider } = await import("../platform");
const { VaultKeyTalkProvider } = await import("../vaults/vault-key-talk");

const { useQuery } = await import("./use-query");

const left = mock(() => {});
afterEach(() => {
	cleanup();
	left.mockClear();
	page.search = {};
});

function Search({ query = "bakery" }: { query?: string }) {
	const input = useRef<HTMLInputElement>(null);
	const keys = useRef(null);
	return (
		<>
			<SearchLine
				input={input}
				query={query}
				onChange={() => {}}
				keys={keys}
				vaultName={undefined}
				onDown={() => {}}
			/>
			<SearchResults
				query={query}
				vaultId={undefined}
				keys={keys}
				field={input}
				onLeave={left}
				onLeaveTop={() => {}}
			/>
		</>
	);
}

/** The page of a search in one Account with these Items. */
async function search(
	query: string,
	items: Parameters<Account["show"]>[1],
	vaults = [vault("Home")],
) {
	const account = await openAccounts("mine");
	await account.show(vaults, items);
	account.render(
		<PlatformProvider
			platform={{ serverUrl: "https://mine.example.test" } as never}
		>
			<ItemsProvider>
				<LeavingProvider>
					<VaultKeyTalkProvider>
						<ItemActionsProvider>
							<FrameContext.Provider
								value={{ focusSearch() {}, newVault() {}, invite() {} }}
							>
								<Search query={query} />
							</FrameContext.Provider>
						</ItemActionsProvider>
					</VaultKeyTalkProvider>
				</LeavingProvider>
			</ItemsProvider>
		</PlatformProvider>,
	);
	await act(() => new Promise((done) => setTimeout(done, 80)));
	return account;
}
type Account = Awaited<ReturnType<typeof openAccounts>>;

test("a screen reader hears how many there are, and which one is marked", async () => {
	const account = await search(
		"bakery",
		Array.from({ length: 1200 }, (_, index) =>
			login(`Bakery ${index}`, "Home"),
		),
	);
	expect(document.querySelector("[aria-live]")?.textContent).toBe(
		"1,200 items found, showing the first 60",
	);

	const field = screen.getByRole("combobox");
	const grid = document.getElementById(
		field.getAttribute("aria-controls") ?? "",
	);
	expect(grid?.getAttribute("role")).toBe("grid");
	const marked = () =>
		document.getElementById(field.getAttribute("aria-activedescendant") ?? "");
	const first = marked()?.textContent;
	expect(marked()?.getAttribute("role")).toBe("row");
	expect(marked()?.getAttribute("aria-selected")).toBe("true");
	await act(async () => fireEvent.keyDown(field, { key: "ArrowDown" }));
	expect(marked()?.getAttribute("aria-selected")).toBe("true");
	expect(marked()?.textContent).not.toBe(first);
	await account.runtime.close();
});

/** The keys below the hits, with what they are for: "Ctrl+CUsername". */
const hints = () =>
	[...screen.getByTestId("search-keys").children].map(
		({ textContent }) => textContent,
	);
const down = () =>
	act(async () =>
		fireEvent.keyDown(screen.getByRole("combobox"), { key: "ArrowDown" }),
	);

test("the keys say what they really copy of the marked hit", async () => {
	const card = {
		...login("Bakery card", "Home"),
		data: {
			category: "credit-card" as const,
			data: { title: "Bakery card", cardNumber: "4111", cvv: "123" },
		},
	};
	const account = await search("bakery", [
		login("Bakery", "Home", { password: "one" }),
		card as never,
	]);
	expect(hints()).toContain("Ctrl+CPassword");
	expect(hints().join()).not.toContain("Username");
	await down();
	expect(hints()).toContain("Ctrl+CCard number");
	expect(hints()).toContain("Ctrl+Shift+CSecurity code");
	await account.runtime.close();
});

test("a hit that holds no value offers none to copy", async () => {
	const account = await search(
		"bakery",
		[login("Something", "Bakery", { username: "ada", password: "one" })],
		[vault("Bakery")],
	);
	expect(hints().join()).not.toContain("Ctrl");
	await account.runtime.close();
});

test("whoever only reads a Vault is led to its Trash and takes nothing out of it", async () => {
	const trashed = (id: string, vaultId: string) => ({
		...login(id, vaultId),
		deletedAt: "2026-01-02",
	});
	const account = await search(
		"bakery",
		[trashed("Old bakery", "Home"), trashed("Other bakery", "Office")],
		[vault("Home"), vault("Office", { role: "read-only" })],
	);
	expect(screen.getAllByText("Restore")).toHaveLength(1);
	navigate.mockClear();
	fireEvent.click(screen.getByText(/Other/));
	expect(navigate.mock.calls).toEqual([[{ to: "/vaults/trash" }]]);
	expect(account.sent("restoreItem")).toEqual([]);
	await account.runtime.close();
});

test("a new Item is in sight, whatever somebody was looking for when they made it", async () => {
	const items = [login("Bakery", "Home"), login("Cinema", "Home")];
	const account = await search("bakery", items);
	for (const [itemId, times] of [
		["Bakery", 0],
		["Cinema", 1],
	] as const) {
		page.search = { itemId };
		// The address has changed, and the page looks at it again.
		await account.show([vault("Home")], items);
		expect(left).toHaveBeenCalledTimes(times);
	}
	await account.runtime.close();
});

test("whoever searches while an Item is open keeps the search, although the card closes a moment later", async () => {
	const items = [login("Bakery", "Home"), login("Cinema", "Home")];
	page.search = { itemId: "Cinema" };
	const account = await search("bakery", items);
	expect(left).not.toHaveBeenCalled();
	// What opens after that is something new.
	for (const search of [{}, { itemId: "Cinema" }]) {
		page.search = search as Record<string, string>;
		await account.show([vault("Home")], items);
		await account.settled();
	}
	expect(left).toHaveBeenCalledTimes(1);
	await account.runtime.close();
});

test("a search ends with its page, and does not come back with it", () => {
	const { result, rerender } = renderHook(useQuery, {
		initialProps: "/vaults",
	});
	act(() => result.current[1]("bakery"));
	expect(result.current[0]).toBe("bakery");
	for (const pathname of ["/team", "/vaults"]) {
		rerender(pathname);
		expect(result.current[0]).toBeNull();
	}
});

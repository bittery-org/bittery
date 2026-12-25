import { afterEach, expect, test } from "bun:test";
import { act, cleanup, fireEvent, screen } from "@testing-library/react";
import { useRef } from "react";
import { login, openAccounts, vault } from "../testing/open-account";

const { ItemsProvider } = await import("../items/items-provider");
const { ItemActionsProvider } = await import("../items/item-actions");
const { SearchLine } = await import("../frame/search-line");
const { SearchResults } = await import("./search-results");
const { LeavingProvider } = await import("../frame/leaving");
const { FrameContext } = await import("../frame/frame-context");
const { PlatformProvider } = await import("../platform");
const { VaultKeyTalkProvider } = await import("../vaults/vault-key-talk");

afterEach(cleanup);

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
				onLeave={() => {}}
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
		<PlatformProvider platform={{} as never}>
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
		"1,200 items found, the first 60 are shown",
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

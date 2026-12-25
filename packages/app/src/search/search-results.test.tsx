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

function Search() {
	const input = useRef<HTMLInputElement>(null);
	const keys = useRef(null);
	return (
		<>
			<SearchLine
				input={input}
				query="bakery"
				onChange={() => {}}
				keys={keys}
				vaultName={undefined}
				onDown={() => {}}
			/>
			<SearchResults
				query="bakery"
				vaultId={undefined}
				keys={keys}
				field={input}
				onLeave={() => {}}
				onLeaveTop={() => {}}
			/>
		</>
	);
}

test("a screen reader hears how many there are, and which one is marked", async () => {
	const account = await openAccounts("mine");
	await account.show(
		[vault("Home")],
		Array.from({ length: 1200 }, (_, index) =>
			login(`Bakery ${index}`, "Home"),
		),
	);
	account.render(
		<PlatformProvider platform={{} as never}>
			<ItemsProvider>
				<LeavingProvider>
					<VaultKeyTalkProvider>
						<ItemActionsProvider>
							<FrameContext.Provider
								value={{ focusSearch() {}, newVault() {}, invite() {} }}
							>
								<Search />
							</FrameContext.Provider>
						</ItemActionsProvider>
					</VaultKeyTalkProvider>
				</LeavingProvider>
			</ItemsProvider>
		</PlatformProvider>,
	);
	await act(() => new Promise((done) => setTimeout(done, 80)));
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

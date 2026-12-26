import { afterEach, expect, test } from "bun:test";
import { cleanup, fireEvent, screen } from "@testing-library/react";
import { useRef, useState } from "react";
import type { Query } from "../search/use-query";
import { openAccounts } from "../testing/open-account";

const { SearchLine } = await import("./search-line");
afterEach(cleanup);

function Page() {
	const input = useRef<HTMLInputElement>(null);
	const keys = useRef(null);
	const [query, setQuery] = useState<Query>(null);
	return (
		<>
			<SearchLine
				input={input}
				query={query}
				onChange={setQuery}
				keys={keys}
				vaultName={undefined}
				onDown={() => {}}
			/>
			<button type="button">Bakery</button>
		</>
	);
}

test("a single letter stays with the browser and with speech control", async () => {
	const account = await openAccounts("mine");
	account.render(<Page />);
	const row = screen.getByText("Bakery");
	const field = screen.getByRole("combobox");
	/** Whether the page took the key for itself. */
	const isTaken = (key: object) => {
		row.focus();
		return !fireEvent.keyDown(row, key);
	};
	expect(isTaken({ key: "/" })).toBe(false);
	expect(isTaken({ key: "k" })).toBe(false);
	expect(isTaken({ key: "k", ctrlKey: true, altKey: true })).toBe(false);
	expect(document.activeElement).toBe(row);

	expect(isTaken({ key: "k", ctrlKey: true })).toBe(true);
	expect(document.activeElement).toBe(field);
	expect(field.getAttribute("aria-expanded")).toBe("true");
	expect(field.getAttribute("aria-keyshortcuts")).toBe("Control+K");
	await account.runtime.close();
});

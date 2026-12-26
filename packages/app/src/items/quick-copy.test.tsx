import { afterEach, expect, test } from "bun:test";
import { setHostClipboard } from "@bittery/ui";
import {
	cleanup,
	fireEvent,
	login,
	openAccounts,
	screen,
	vault,
} from "../testing/open-account";

const { ItemsProvider, useItems } = await import("./items-provider");
const { QuickCopies } = await import("./quick-copy");
afterEach(cleanup);

function Copies() {
	const [item] = useItems().listedItems;
	return item ? <QuickCopies item={item} /> : null;
}

test("the button that copied the password offers the code, and keeps the focus", async () => {
	setHostClipboard(async () => {});
	const account = await openAccounts("mine");
	await account.show(
		[vault("Home")],
		[
			{
				...login("Bakery", "Home", { username: "ada", password: "one" }),
				hasTotp: true,
			} as never,
		],
	);
	account.render(
		<ItemsProvider>
			<Copies />
		</ItemsProvider>,
	);
	const button = screen.getByLabelText("Copy Password: Bakery");
	button.focus();
	fireEvent.click(button);
	await account.settled();
	expect(screen.getByLabelText("Copy One-time code: Bakery")).toBe(button);
	expect(document.activeElement).toBe(button);
	// Held down it does not go on by itself.
	expect(fireEvent.keyDown(button, { key: "Enter", repeat: true })).toBe(false);
	await account.runtime.close();
});

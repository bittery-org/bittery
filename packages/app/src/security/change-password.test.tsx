import { afterEach, expect, mock, test } from "bun:test";
import { RuntimeRequestError } from "@bittery/client-runtime/client";
import {
	cleanup,
	fireEvent,
	login,
	openAccounts,
	screen,
	vault,
} from "../testing/open-account";

const said: string[] = [];
const say = Object.assign((text: string) => said.push(text), {
	error: (text: string) => said.push(`problem: ${text}`),
});
mock.module("../frame/messages", () => ({ useToast: () => say }));
mock.module("../items/item-actions", () => ({
	useItemActions: () => ({ canWrite: () => true }),
}));
mock.module("../items/entry/made-passwords", () => ({
	useMadePasswords: () => ({ waitingFor: () => "sixteen-signs-ok" }),
}));
mock.module("../team/former-member", () => ({ useWhoSaw: () => undefined }));
const { ItemsProvider, useItems } = await import("../items/items-provider");
const { ChangePassword } = await import("./change-password");

afterEach(cleanup);

function Page() {
	const [item] = useItems().items;
	return item ? <ChangePassword item={item} onSaved={() => {}} /> : null;
}

test("another password is only announced when there is one", async () => {
	const account = await openAccounts("mine");
	let makes = async (): Promise<object> => {
		throw new RuntimeRequestError("RUNTIME_CLOSED", "gone");
	};
	Object.assign(account.runtime, { makePassword: () => makes() });
	await account.show([vault("Home")], [login("Forum", "Home")]);
	account.render(
		<ItemsProvider>
			<Page />
		</ItemsProvider>,
	);
	const askForOther = async () => {
		fireEvent.click(screen.getByText("No, another one"));
		await account.settled();
	};
	await askForOther();
	expect(said).toHaveLength(1);
	expect(said[0]).toStartWith("problem: ");

	makes = async () => ({ password: "twelve-signs" });
	await askForOther();
	expect(said).toHaveLength(2);
	expect(said[1]).toContain("12");
	expect(document.body.textContent).toContain("twelve-signs");
	await account.runtime.close();
});

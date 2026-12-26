import { afterEach, expect, test } from "bun:test";
import { useState } from "react";
import {
	cleanup,
	fireEvent,
	openAccounts,
	screen,
} from "../testing/open-account";

const { ServerStep } = await import("./server-step");
afterEach(cleanup);

function Page() {
	const [address, setAddress] = useState("");
	return (
		<ServerStep
			address={address}
			onAddressChange={setAddress}
			connect={() => {
				throw new Error("nobody connects");
			}}
			onFound={() => {}}
		/>
	);
}

test("the yes to a connection without encryption holds for one address", async () => {
	const account = await openAccounts("mine");
	account.render(<Page />);
	const write = (value: string) =>
		fireEvent.change(screen.getByRole("textbox"), { target: { value } });
	write("http://one.example");
	fireEvent.click(screen.getByRole("switch"));
	expect(screen.getByRole("switch", { checked: true })).toBeTruthy();
	write("http://other.example");
	expect(screen.getByRole("switch", { checked: false })).toBeTruthy();
	await account.runtime.close();
});

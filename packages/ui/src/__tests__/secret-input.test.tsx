import { afterEach, expect, test } from "bun:test";
import { I18nProvider } from "@bittery/i18n/react/browser";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { useState } from "react";
import { Field } from "../components/field";
import { GroupedInput } from "../components/input";
import { SecretInput } from "../components/secret-input";

afterEach(cleanup);

const MASTER_PASSWORD = "am Seeblick steht ein Boot";

function Form() {
	const [password, setPassword] = useState("");
	const [number, setNumber] = useState("");
	return (
		<I18nProvider>
			<Field label="Password">
				<SecretInput
					value={password}
					onValueChange={(next) => setPassword(next.slice(0, 26))}
				/>
			</Field>
			<Field label="Number">
				<GroupedInput
					value={number}
					onChange={setNumber}
					format={(raw) =>
						raw.replace(/\D/g, "").replace(/(.{4})(?=.)/g, "$1 ")
					}
				/>
			</Field>
			<button type="button" onClick={() => setPassword("")}>
				Empty
			</button>
		</I18nProvider>
	);
}

const field = (label: string) =>
	screen.getByLabelText<HTMLInputElement>(label, {
		selector: "input, textarea",
	});
const write = (label: string, value: string) =>
	fireEvent.change(field(label), { target: { value } });

test("a field shows what its owner says, and nothing else on the page does", () => {
	const { container } = render(<Form />);
	write("Password", MASTER_PASSWORD);
	write("Number", "42424242");
	expect(field("Password").value).toBe(MASTER_PASSWORD);
	expect(field("Number").value).toBe("4242 4242");
	expect(container.innerHTML).not.toContain("Seeblick");
	expect(container.innerHTML).not.toContain("4242");

	// The owner takes no more than 26 signs.
	write("Password", `${MASTER_PASSWORD}!`);
	expect(field("Password").value).toBe(MASTER_PASSWORD);

	fireEvent.click(screen.getByRole("button", { name: "Empty" }));
	expect(field("Password").value).toBe("");
});

test("the browser fills no saved password in unless a field asks for it", () => {
	render(
		<I18nProvider>
			<SecretInput aria-label="Of an Item" value="" />
			<SecretInput aria-label="Shown" isOpen value="" />
			<SecretInput
				aria-label="To unlock"
				autoComplete="current-password"
				value=""
			/>
		</I18nProvider>,
	);
	const asks = (label: string) => field(label).getAttribute("autocomplete");
	expect(asks("Of an Item")).toBe("new-password");
	expect(asks("Shown")).toBe("new-password");
	expect(asks("To unlock")).toBe("current-password");
});

test("the eye shows what is written, and it can be changed then too", () => {
	render(<Form />);
	write("Password", "Boot");
	fireEvent.click(screen.getByRole("button", { name: "Show" }));
	expect(field("Password").type).not.toBe("password");
	expect(field("Password").value).toBe("Boot");
	write("Password", "Boote");
	expect(field("Password").value).toBe("Boote");
});

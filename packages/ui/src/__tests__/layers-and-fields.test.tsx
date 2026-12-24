import { afterEach, expect, test } from "bun:test";
import { I18nProvider } from "@bittery/i18n/react/browser";
import { useForm } from "@tanstack/react-form";
import {
	act,
	cleanup,
	fireEvent,
	render,
	screen,
	waitFor,
} from "@testing-library/react";
import { useState } from "react";
import { Button } from "../components/button";
import { Checkbox } from "../components/checkbox";
import {
	Dialog,
	DialogContent,
	DialogDescription,
	DialogTitle,
} from "../components/dialog";
import { Label } from "../components/label";
import { Menu, MenuContent, MenuItem, MenuTrigger } from "../components/menu";
import { Question } from "../components/question";
import {
	Select,
	SelectContent,
	SelectItem,
	SelectTrigger,
	SelectValue,
} from "../components/select";

afterEach(cleanup);

const pressEscape = () =>
	fireEvent.keyDown(document.activeElement ?? document.body, {
		key: "Escape",
	});
const button = (name: string) => screen.getByRole("button", { name });
const focused = (element: HTMLElement) =>
	waitFor(() => expect(document.activeElement === element).toBe(true));

function DialogFromMenu({ busy = false }: { busy?: boolean }) {
	const [open, setOpen] = useState(false);
	return (
		<>
			<Menu>
				<MenuTrigger render={<Button variant="main" />}>More</MenuTrigger>
				<MenuContent>
					<MenuItem onClick={() => setOpen(true)}>Members</MenuItem>
				</MenuContent>
			</Menu>
			<Dialog open={open} onOpenChange={(next) => !busy && setOpen(next)}>
				<DialogContent>
					<DialogTitle>Members</DialogTitle>
					<DialogDescription>Who sees this Vault</DialogDescription>
					<Question
						trigger={<Button variant="main">Remove</Button>}
						title="Remove?"
						description="They lose access"
						cancelLabel="Keep"
						confirmLabel="Yes"
						onConfirm={() => {}}
					/>
				</DialogContent>
			</Dialog>
		</>
	);
}

async function openFromMenu() {
	act(() => button("More").focus());
	fireEvent.click(button("More"));
	fireEvent.click(await screen.findByRole("menuitem", { name: "Members" }));
	await screen.findByRole("dialog", { name: "Members" });
}

test("Escape closes one layer at a time and focus goes back to what opened it", async () => {
	render(<DialogFromMenu />, { wrapper: I18nProvider });
	await openFromMenu();

	const remove = button("Remove");
	act(() => remove.focus());
	fireEvent.click(remove);
	await screen.findByRole("alertdialog", { name: "Remove?" });
	await focused(button("Keep"));

	pressEscape();
	await waitFor(() => expect(screen.queryByRole("alertdialog")).toBeNull());
	expect(screen.queryByRole("dialog", { name: "Members" })).not.toBeNull();
	await focused(remove);

	pressEscape();
	await waitFor(() => expect(screen.queryByRole("dialog")).toBeNull());
	await focused(button("More"));
});

test("a dialog whose owner refuses to close stays open on Escape", async () => {
	render(<DialogFromMenu busy />, { wrapper: I18nProvider });
	await openFromMenu();
	pressEscape();
	await act(() => new Promise((resolve) => setTimeout(resolve, 50)));
	expect(screen.queryByRole("dialog", { name: "Members" })).not.toBeNull();
});

const vaults = Array.from({ length: 60 }, (_, index) => ({
	value: `vault-${index}`,
	label: `Customer ${index}`,
}));

function VaultForm({ onSubmit }: { onSubmit: (value: unknown) => void }) {
	const form = useForm({
		defaultValues: { vault: null as string | null, shared: false },
		onSubmit: ({ value }) => onSubmit(value),
	});
	return (
		<form
			onSubmit={(event) => {
				event.preventDefault();
				void form.handleSubmit();
			}}
		>
			<form.Field
				name="vault"
				validators={{
					onSubmit: ({ value }) => (value ? undefined : "Choose a Vault"),
				}}
			>
				{(field) => (
					<>
						<Label htmlFor="vault">Vault</Label>
						<Select
							items={vaults}
							value={field.state.value}
							onValueChange={field.handleChange}
						>
							<SelectTrigger id="vault">
								<SelectValue placeholder="None yet" />
							</SelectTrigger>
							<SelectContent>
								{vaults.map((vault) => (
									<SelectItem key={vault.value} value={vault.value}>
										{vault.label}
									</SelectItem>
								))}
							</SelectContent>
						</Select>
						{field.state.meta.errors.map((error) => (
							<p key={error} role="alert">
								{error}
							</p>
						))}
					</>
				)}
			</form.Field>
			<form.Field name="shared">
				{(field) => (
					<>
						<Checkbox
							id="shared"
							checked={field.state.value}
							onCheckedChange={field.handleChange}
						/>
						<Label htmlFor="shared">Shared</Label>
					</>
				)}
			</form.Field>
			<Button variant="main" type="submit">
				Save
			</Button>
		</form>
	);
}

test("a form gets the value of a Select and a Checkbox, and the Select shows its label", async () => {
	const submitted: unknown[] = [];
	render(<VaultForm onSubmit={(value) => submitted.push(value)} />);
	const select = screen.getByRole("combobox", { name: "Vault" });
	expect(select.textContent).toBe("None yet");

	fireEvent.click(button("Save"));
	expect((await screen.findByRole("alert")).textContent).toBe("Choose a Vault");
	expect(submitted).toEqual([]);

	fireEvent.click(select);
	const option = await screen.findByRole("option", { name: "Customer 42" });
	expect(screen.getAllByRole("option")).toHaveLength(60);
	// A press has to start on the option, as with a real mouse.
	fireEvent.pointerDown(option);
	fireEvent.click(option);
	await waitFor(() => expect(select.textContent).toBe("Customer 42"));

	fireEvent.click(screen.getByLabelText("Shared"));
	expect(
		screen
			.getByRole("checkbox", { name: "Shared" })
			.getAttribute("aria-checked"),
	).toBe("true");

	fireEvent.submit(select.closest("form") as HTMLFormElement);
	await waitFor(() =>
		expect(submitted).toEqual([{ vault: "vault-42", shared: true }]),
	);
});

test("a Button that renders a link stays a link", () => {
	render(<Button variant="main" render={<a href="/vaults">Home</a>} />);
	expect(screen.getByRole("link", { name: "Home" }).dataset.slot).toBe(
		"button",
	);
});

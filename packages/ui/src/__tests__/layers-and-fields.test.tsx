import { afterEach, expect, test } from "bun:test";
import { I18nProvider } from "@bittery/i18n/react/browser";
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
import {
	Dialog,
	DialogContent,
	DialogDescription,
	DialogTitle,
} from "../components/dialog";
import { Menu, MenuContent, MenuItem, MenuTrigger } from "../components/menu";
import { Question } from "../components/question";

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

test("a Button that renders a link stays a link", () => {
	render(<Button variant="main" render={<a href="/vaults">Home</a>} />);
	expect(screen.getByRole("link", { name: "Home" }).dataset.slot).toBe(
		"button",
	);
});

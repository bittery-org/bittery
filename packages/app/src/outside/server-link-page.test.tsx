import { afterEach, expect, mock, test } from "bun:test";
import { I18nProvider } from "@bittery/i18n/react/browser";
import {
	act,
	cleanup,
	fireEvent,
	render,
	screen,
} from "@testing-library/react";
import { useState } from "react";
import { ServerLinkPage } from "./server-link-page";

afterEach(cleanup);

const settled = () => act(() => new Promise((done) => setTimeout(done, 50)));

test("the page of a link is a dialog that Escape closes, and the focus goes back", async () => {
	const onConnect = mock(() => {});
	function App() {
		const [isOpen, setIsOpen] = useState(false);
		return (
			<>
				<input aria-label="Below" onChange={() => setIsOpen(true)} />
				{isOpen && (
					<ServerLinkPage
						host="passwords.example.test"
						onConnect={onConnect}
						onCancel={() => setIsOpen(false)}
					/>
				)}
			</>
		);
	}
	render(<App />, { wrapper: I18nProvider });
	const below = screen.getByLabelText("Below");
	below.focus();
	fireEvent.change(below, { target: { value: "a" } });
	await settled();
	const dialog = screen.getByRole("dialog", { name: "passwords.example.test" });
	expect(dialog.contains(document.activeElement)).toBe(true);
	fireEvent.keyDown(document.activeElement ?? document.body, { key: "Escape" });
	await settled();
	expect(screen.queryByRole("dialog") === null).toBe(true);
	expect(document.activeElement === below).toBe(true);
	expect(onConnect).not.toHaveBeenCalled();
});

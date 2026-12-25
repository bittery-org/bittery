import { afterEach, expect, mock, test } from "bun:test";
import { cleanup, fireEvent, render } from "@testing-library/react";

const restart = mock(async () => {});
mock.module("./native", () => ({ restart }));
const { MissingKey } = await import("./missing-key");

afterEach(cleanup);

test("without the key the app says where it is, and only a new start asks again", () => {
	const view = render(<MissingKey />);
	expect(view.container.textContent).toContain("GNOME Keyring or KWallet");
	expect(restart).not.toHaveBeenCalled();
	fireEvent.click(view.getByRole("button", { name: "Try again" }));
	expect(restart).toHaveBeenCalledTimes(1);
});

import { afterEach, expect, mock, test } from "bun:test";
import { cleanup, fireEvent, render, screen } from "@testing-library/react";
import { Button } from "../components/button";

afterEach(cleanup);

test("a busy button does nothing, whatever `disabled` says", () => {
	const onClick = mock(() => {});
	const button = (busy: string | false) => (
		<Button busy={busy} disabled={false} onClick={onClick}>
			Save
		</Button>
	);
	const { rerender } = render(button("Saving"));
	fireEvent.click(screen.getByRole("button", { name: "Saving" }));
	expect(onClick).not.toHaveBeenCalled();
	rerender(button(false));
	fireEvent.click(screen.getByRole("button", { name: "Save" }));
	expect(onClick).toHaveBeenCalledTimes(1);
});

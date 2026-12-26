import { afterAll, beforeAll, expect, jest, test } from "bun:test";
import { fireEvent, render } from "@bittery/app/testing";
import { act } from "react";
import { useIsReadable } from "../../src/window/app";

// The one of the same document as the elements.
Object.assign(globalThis, { AbortController: window.AbortController });
beforeAll(() => {
	jest.useFakeTimers();
});
afterAll(() => {
	jest.useRealTimers();
});

const Button = () => (
	<button type="button" disabled={!useIsReadable()}>
		Sign in
	</button>
);

test("the window can be answered half a second after the last press that came too early", () => {
	const view = render(<Button />);
	const button = view.getByRole("button") as HTMLButtonElement;
	const isReadyAfter = (ms: number) => {
		act(() => {
			jest.advanceTimersByTime(ms);
		});
		return !button.disabled;
	};
	expect(isReadyAfter(499)).toBe(false);
	fireEvent.pointerDown(document.body);
	expect(isReadyAfter(499)).toBe(false);
	fireEvent.keyDown(document.body, { key: "Enter", repeat: true });
	expect(isReadyAfter(499)).toBe(false);
	// Whoever types their password is not pressing anything.
	fireEvent.keyDown(document.body, { key: "s" });
	expect(isReadyAfter(1)).toBe(true);
	fireEvent.pointerDown(document.body);
	expect(isReadyAfter(0)).toBe(true);
});

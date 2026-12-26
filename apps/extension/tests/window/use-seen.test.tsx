import { afterAll, beforeEach, expect, spyOn, test } from "bun:test";
import { cleanup, fireEvent, render } from "@bittery/app/testing";
import { useRef } from "react";
import { useSeen } from "../../src/list/use-seen";

let now = 0;
const clock = spyOn(performance, "now").mockImplementation(() => now);
afterAll(() => clock.mockRestore());

/** What the browser says about the frame. */
let sees: (isVisible: boolean) => void = () => {};
let screen = new window.EventTarget();
/** The page makes the frame smaller or larger. The browser may say so only after the next click. */
const resize = (ratio: number, { isTold = true } = {}) => {
	Object.assign(globalThis, { devicePixelRatio: ratio });
	if (isTold) screen.dispatchEvent(new window.Event("change"));
};
Object.assign(globalThis, {
	IntersectionObserver: class {
		constructor(hear: (entries: object[]) => void) {
			sees = (isVisible) => hear([{ isVisible }]);
		}
		observe() {}
		disconnect() {}
	},
	matchMedia: () => {
		screen = new window.EventTarget();
		return screen;
	},
	// Those of the same document as the elements.
	AbortController: window.AbortController,
	MouseEvent: window.MouseEvent,
});

function List({ pageRatio }: { pageRatio?: number }) {
	const sight = useRef<HTMLDivElement>(null);
	const isSeen = useSeen(sight, pageRatio);
	return (
		<div ref={sight} data-testid="sight">
			<button
				type="button"
				onClick={({ nativeEvent, currentTarget }) => {
					currentTarget.value = String(isSeen(nativeEvent));
				}}
			>
				Row
			</button>
		</div>
	);
}

/** The list stands there from now on, and the pointer is in it. */
function open(pageRatio?: number) {
	const view = render(<List pageRatio={pageRatio} />);
	const row = view.getByRole("button") as HTMLButtonElement;
	fireEvent.pointerEnter(view.getByTestId("sight"));
	sees(true);
	return {
		pageHas: (ratio: number) => {
			view.rerender(<List pageRatio={ratio} />);
			sees(true);
		},
		pointerComes: () => fireEvent.pointerEnter(view.getByTestId("sight")),
		/** Whether a click counts after so many milliseconds. */
		countsAfter: (ms: number) => {
			now += ms;
			fireEvent.click(row, { detail: 1 });
			return row.value === "true";
		},
	};
}

beforeEach(() => {
	cleanup();
	now = 10_000;
	resize(1);
});

test("a click counts once the list has been in sight for half a second", () => {
	const list = open(1);
	expect(list.countsAfter(499)).toBe(false);
	expect(list.countsAfter(1)).toBe(true);
	sees(false);
	expect(list.countsAfter(5_000)).toBe(false);
	sees(true);
	expect(list.countsAfter(499)).toBe(false);
	expect(list.countsAfter(1)).toBe(true);
	// The pointer has to be there for a moment too.
	list.pointerComes();
	expect(list.countsAfter(149)).toBe(false);
	expect(list.countsAfter(1)).toBe(true);
});

test("the half second begins anew when the list gets its own size back", () => {
	for (const size of [0.2, 0.97, 1.03, 1.5])
		for (const isTold of [true, false]) {
			cleanup();
			resize(1);
			const list = open(1);
			expect(list.countsAfter(500)).toBe(true);
			resize(size);
			expect(list.countsAfter(5_000)).toBe(false);
			resize(1, { isTold });
			// The click itself is what notices it.
			if (!isTold) expect(list.countsAfter(5_000)).toBe(false);
			expect(list.countsAfter(499)).toBe(false);
			expect(list.countsAfter(1)).toBe(true);
		}
});

test("whoever zooms goes on after half a second, and without the size of the page nothing counts", () => {
	const list = open();
	expect(list.countsAfter(5_000)).toBe(false);
	list.pageHas(1);
	expect(list.countsAfter(500)).toBe(true);
	// The browser rounds.
	resize(1.51);
	expect(list.countsAfter(5_000)).toBe(false);
	list.pageHas(1.5);
	expect(list.countsAfter(499)).toBe(false);
	expect(list.countsAfter(1)).toBe(true);
});

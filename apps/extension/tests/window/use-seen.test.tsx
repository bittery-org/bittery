import { afterAll, beforeEach, expect, spyOn, test } from "bun:test";
import { cleanup, fireEvent, render } from "@bittery/app/testing";
import { type Seen, useSeen } from "../../src/list/use-seen";
import { MOVED } from "../../src/runtime/list-messages";

let now = 0;
const clock = spyOn(performance, "now").mockImplementation(() => now);
afterAll(() => clock.mockRestore());

/** What the browser says about the frame. */
let sees: (isVisible: boolean) => void = () => {};
let observations = 0;
let screen = new window.EventTarget();
/** The page makes the frame smaller or larger. The browser may say so only after the next click. */
const resize = (ratio: number, { isTold = true } = {}) => {
	Object.assign(globalThis, { devicePixelRatio: ratio });
	if (isTold) screen.dispatchEvent(new window.Event("change"));
};
const moveWindow = (to: number) =>
	Object.assign(globalThis, { screenX: to, screenY: 0 });
Object.assign(globalThis, {
	IntersectionObserver: class {
		constructor(hear: (entries: object[]) => void) {
			sees = (isVisible) => hear([{ isVisible }]);
		}
		observe() {
			observations++;
		}
		unobserve() {}
		disconnect() {}
	},
	matchMedia: () => {
		screen = new window.EventTarget();
		return screen;
	},
	// Those of the same document as the elements.
	AbortController: window.AbortController,
	HTMLInputElement: window.HTMLInputElement,
});

let seen: Seen;
let presses = 0;
function List({ pageRatio }: { pageRatio?: number }) {
	seen = useSeen(pageRatio);
	return (
		<button type="button" onClick={() => presses++}>
			Row
		</button>
	);
}

const pointerComes = () =>
	document.documentElement.dispatchEvent(
		new window.PointerEvent("pointerenter"),
	);

/** The list stands there from now on, and the pointer is in it. */
function open(pageRatio?: number) {
	cleanup();
	resize(1);
	moveWindow(0);
	const view = render(<List pageRatio={pageRatio} />);
	const row = view.getByRole("button");
	pointerComes();
	sees(true);
	const counts = (act: () => void) => {
		const before = presses;
		act();
		return presses > before;
	};
	const press = () => {
		fireEvent.pointerDown(row);
		fireEvent.mouseDown(row);
	};
	const letGo = () => {
		fireEvent.pointerUp(row);
		fireEvent.mouseUp(row);
		fireEvent.click(row, { detail: 1 });
	};
	return {
		pageHas: (ratio: number) => {
			view.rerender(<List pageRatio={ratio} />);
			sees(true);
		},
		/** Whether a press counts after so many milliseconds. */
		pressAfter: (ms: number, held = 0) =>
			counts(() => {
				now += ms;
				press();
				now += held;
				letGo();
			}),
		enterAfter: (ms: number, repeat = false) =>
			counts(() => {
				now += ms;
				// The browser clicks the button for it, unless somebody says no.
				if (fireEvent.keyDown(row, { key: "Enter", repeat }))
					fireEvent.click(row, { detail: 0 });
			}),
	};
}

beforeEach(() => {
	now = 10_000;
});

test("a press counts once the list has been in sight for half a second", () => {
	expect(open(1).pressAfter(499)).toBe(false);
	expect(open(1).pressAfter(500)).toBe(true);
	const list = open(1);
	now += 5_000;
	sees(false);
	expect(list.pressAfter(5_000)).toBe(false);
	for (const [ms, counts] of [
		[499, false],
		[500, true],
	] as const) {
		const list = open(1);
		sees(false);
		now += 5_000;
		sees(true);
		expect(list.pressAfter(ms)).toBe(counts);
	}
	// The pointer has to be there for a moment too.
	for (const [ms, counts] of [
		[149, false],
		[150, true],
	] as const) {
		const list = open(1);
		now += 5_000;
		pointerComes();
		expect(list.pressAfter(ms)).toBe(counts);
	}
});

test("a press that comes too early begins the half second anew", () => {
	const list = open(1);
	for (let n = 0; n < 20; n++) expect(list.pressAfter(200)).toBe(false);
	expect(list.pressAfter(499)).toBe(false);
	expect(list.pressAfter(500)).toBe(true);
	// From then on it goes on as fast as somebody likes.
	expect(list.pressAfter(100)).toBe(true);
});

test("a press counts from when it begins", () => {
	expect(open(1).pressAfter(400, 300)).toBe(false);
	expect(open(1).pressAfter(500, 300)).toBe(true);
	const list = open(1);
	expect(list.enterAfter(500)).toBe(true);
	// The key stays down.
	for (let n = 0; n < 40; n++) expect(list.enterAfter(30, true)).toBe(false);
	expect(list.enterAfter(30)).toBe(true);
});

const says = (data: string) =>
	window.dispatchEvent(
		new window.MessageEvent("message", { data, source: window.parent }),
	);

test("after a hint has covered the list it asks the browser again before the first press", () => {
	const list = open(1);
	sees(false);
	const before = observations;
	says(MOVED);
	expect(observations).toBeGreaterThan(before);
	expect(list.pressAfter(1_000)).toBe(false);
	sees(true);
	expect(list.pressAfter(499)).toBe(false);
	expect(list.pressAfter(500)).toBe(true);
});

test("the half second begins anew when there is something else to see", () => {
	for (const [name, change, isNew] of [
		["the list has moved", () => says(MOVED), true],
		["the page says anything", () => says("anything"), false],
		["the window has moved", () => moveWindow(300), true],
		["something new stands in it", () => seen.renew(), true],
	] as const) {
		const list = open(1);
		expect(list.pressAfter(500)).toBe(true);
		change();
		expect([name, list.pressAfter(499)]).toEqual([name, !isNew]);
		expect(list.pressAfter(500)).toBe(true);
	}
});

test("whoever moves the window and comes back goes on after half a second", () => {
	const list = open(1);
	now += 5_000;
	moveWindow(300);
	pointerComes();
	expect(list.pressAfter(500)).toBe(true);
});

test("the half second begins anew when the list gets its own size back", () => {
	for (const size of [0.2, 0.97, 1.03, 1.5])
		for (const isTold of [true, false]) {
			const list = open(1);
			expect(list.pressAfter(500)).toBe(true);
			resize(size);
			expect(list.pressAfter(5_000)).toBe(false);
			now += 5_000;
			resize(1, { isTold });
			// The press itself is what notices it.
			if (!isTold) expect(list.pressAfter(5_000)).toBe(false);
			expect(list.pressAfter(499)).toBe(false);
			expect(list.pressAfter(500)).toBe(true);
		}
});

test("whoever zooms goes on after half a second, and without the size of the page nothing counts", () => {
	const list = open();
	expect(list.pressAfter(5_000)).toBe(false);
	list.pageHas(1);
	expect(list.pressAfter(500)).toBe(true);
	// The browser rounds.
	resize(1.51);
	expect(list.pressAfter(5_000)).toBe(false);
	list.pageHas(1.5);
	expect(list.pressAfter(499)).toBe(false);
	expect(list.pressAfter(500)).toBe(true);
});

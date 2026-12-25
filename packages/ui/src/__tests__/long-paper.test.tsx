import { afterEach, expect, test } from "bun:test";
import { act, cleanup, render, screen } from "@testing-library/react";
import { LongPaper } from "../components/long-paper";

// The DOM of the tests has these only at its window.
Object.assign(globalThis, {
	innerHeight: 800,
	addEventListener: window.addEventListener.bind(window),
	removeEventListener: window.removeEventListener.bind(window),
});

afterEach(cleanup);

const entries = Array.from({ length: 500 }, (_, index) => index);

const paper = (openIndex: number) => (
	<LongPaper entries={entries} openIndex={openIndex}>
		{(entry) => (
			<li key={entry} data-testid="row">
				{entry === openIndex ? <input aria-label="Open" /> : entry}
			</li>
		)}
	</LongPaper>
);

/** The page is scrolled so far that this row is at the top of the window. */
async function scrollTo(row: number) {
	const list = screen.getByRole("list");
	list.getBoundingClientRect = () => ({ top: -44 * row }) as DOMRect;
	await act(async () => {
		window.dispatchEvent(new window.Event("scroll"));
		await new Promise((done) => requestAnimationFrame(done));
	});
}

const rowsAbove = (element: Element) => {
	let rows = 0;
	for (let at = element.previousElementSibling; at; ) {
		const gap = /calc\((\d+)/.exec(at.getAttribute("style") ?? "");
		rows += gap ? Number(gap[1]) : 1;
		at = at.previousElementSibling;
	}
	return rows;
};

test("the open row stays the same one at its place, however far somebody scrolls", async () => {
	render(paper(5));
	const field = screen.getByLabelText<HTMLInputElement>("Open");
	field.value = "Not saved yet";
	field.focus();
	for (const row of [300, 0, 480]) {
		await scrollTo(row);
		expect(screen.getByLabelText("Open") === field).toBe(true);
		expect(document.activeElement === field).toBe(true);
		expect(rowsAbove(field.closest("li") as Element)).toBe(5);
	}
});

test("a row that is open below the window has its place too", async () => {
	render(paper(400));
	const row = screen.getByLabelText("Open").closest("li") as Element;
	expect(rowsAbove(row)).toBe(400);
	expect(screen.getAllByTestId("row").length).toBeLessThan(100);
});

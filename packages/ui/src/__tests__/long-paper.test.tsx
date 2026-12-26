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

test("each row says which one of how many it is, and the one with the focus stays", async () => {
	render(
		<LongPaper entries={entries} openIndex={-1}>
			{(entry, _, place) => (
				<li key={entry} {...place}>
					<button type="button">{`Row ${entry}`}</button>
				</li>
			)}
		</LongPaper>,
	);
	const row = screen.getByText("Row 7");
	expect(row.closest("li")?.getAttribute("aria-posinset")).toBe("8");
	expect(row.closest("li")?.getAttribute("aria-setsize")).toBe("500");
	await act(async () => row.focus());
	await scrollTo(300);
	expect(document.activeElement === row).toBe(true);
	expect(rowsAbove(row.closest("li") as Element)).toBe(7);

	await act(async () => screen.getByText("Row 300").focus());
	expect(screen.queryByText("Row 7")).toBeNull();
});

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
async function scrollTo(row: number, height = 44) {
	const list = screen.getByRole("list");
	list.getBoundingClientRect = () => ({ top: -height * row }) as DOMRect;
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

test("with larger text the rows that are in sight are drawn", async () => {
	const { style } = document.documentElement;
	style.setProperty("--spacing-row", "2.75rem");
	style.fontSize = "32px";
	render(paper(-1));
	await scrollTo(250, 88);
	screen.getByText("250");
	screen.getByText("258");
	style.cssText = "";
});

test("rows below a very high open one are drawn", async () => {
	render(
		<LongPaper entries={entries} openIndex={2}>
			{(entry) => (
				<li
					key={entry}
					data-open={entry === 2 ? "" : undefined}
					ref={(row) => {
						if (row && entry === 2)
							Object.defineProperty(row, "offsetHeight", { value: 4444 });
					}}
				>
					{entry}
				</li>
			)}
		</LongPaper>,
	);
	// 100 rows more are taken by the open one.
	await scrollTo(200);
	screen.getByText("100");
});

test("of many lists below each other only the rows near the window are ever made", () => {
	const lists = Array.from({ length: 55 }, (_, index) => index);
	const { getBoundingClientRect } = window.HTMLElement.prototype;
	window.HTMLElement.prototype.getBoundingClientRect = function () {
		return { top: 1300 * Number(this.getAttribute("aria-label")) } as DOMRect;
	};
	let made = 0;
	render(
		lists.map((list) => (
			<LongPaper
				key={list}
				aria-label={String(list)}
				entries={entries.slice(0, 28)}
				openIndex={-1}
			>
				{(entry) => {
					made += 1;
					return <li key={entry} data-testid="row" />;
				}}
			</LongPaper>
		)),
	);
	window.HTMLElement.prototype.getBoundingClientRect = getBoundingClientRect;
	expect(screen.getAllByTestId("row").length).toBeGreaterThan(20);
	expect(made).toBeLessThan(100);
});

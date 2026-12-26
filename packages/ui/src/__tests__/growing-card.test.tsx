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
import { CardList } from "../components/growing-card";
import { Menu, MenuContent, MenuItem, MenuTrigger } from "../components/menu";
import { Row } from "../components/row";

// What jsdom lacks because it lays nothing out. Somebody who wants no movement sees the same states.
Object.assign(globalThis, {
	innerHeight: 800,
	innerWidth: 390,
	scrollY: 0,
	scrollBy: () => {},
	getSelection: () => window.getSelection(),
	CSS: { escape: (text: string) => text },
	matchMedia: (query: string) => ({
		matches: query.includes("prefers-reduced-motion"),
		addEventListener() {},
		removeEventListener() {},
	}),
});
window.Range.prototype.getBoundingClientRect = () => new window.DOMRect();

afterEach(cleanup);

function People({
	names = ["Lena", "Jonas", "Mila"],
	onLeaveTop,
}: {
	names?: string[];
	onLeaveTop?: () => void;
}) {
	const [openId, setOpenId] = useState<string | null>(null);
	const close = () => setOpenId(null);
	return (
		<main tabIndex={-1}>
			<p>Beside</p>
			<CardList openId={openId} onClose={close} onLeaveTop={onLeaveTop}>
				<ul>
					{names.map((name) => (
						<Row
							key={name}
							id={name}
							title={name}
							onOpen={() => (openId === name ? close() : setOpenId(name))}
							card={
								openId === name
									? {
											onClose: close,
											testId: "card",
											content: <p>About {name}</p>,
											tools: (
												<Menu>
													<MenuTrigger>More</MenuTrigger>
													<MenuContent>
														<MenuItem>Remove</MenuItem>
													</MenuContent>
												</Menu>
											),
										}
									: null
							}
						/>
					))}
				</ul>
			</CardList>
		</main>
	);
}

const show = (element: React.ReactElement) =>
	render(element, { wrapper: I18nProvider });
const row = (name: string) => screen.getByRole("button", { name });
const press = (key: string) =>
	fireEvent.keyDown(document.activeElement ?? document.body, { key });
const isFocused = (element: HTMLElement) =>
	waitFor(() => expect(document.activeElement === element).toBe(true));
const click = (element: HTMLElement) => {
	fireEvent.pointerDown(element);
	fireEvent.click(element);
};

test("a row opens where it stands, and Escape closes it and leaves the focus on it", async () => {
	show(<People />);
	act(() => row("Jonas").focus());
	fireEvent.click(row("Jonas"));
	screen.getByText("About Jonas");
	expect(row("Jonas").getAttribute("aria-expanded")).toBe("true");

	press("Escape");
	await waitFor(() => expect(screen.queryByText("About Jonas")).toBeNull());
	await isFocused(row("Jonas"));
});

test("Escape closes the menu first and the card after it", async () => {
	show(<People />);
	fireEvent.click(row("Lena"));
	const more = screen.getByRole("button", { name: "More" });
	act(() => more.focus());
	fireEvent.click(more);
	await screen.findByRole("menuitem", { name: "Remove" });

	press("Escape");
	await waitFor(() => expect(screen.queryByRole("menuitem")).toBeNull());
	screen.getByText("About Lena");

	press("Escape");
	await waitFor(() => expect(screen.queryByText("About Lena")).toBeNull());
});

test("a click beside the card closes it, a click in it does not", async () => {
	show(<People />);
	fireEvent.click(row("Lena"));
	click(screen.getByText("About Lena"));
	screen.getByText("About Lena");
	click(screen.getByText("Beside"));
	await waitFor(() => expect(screen.queryByText("About Lena")).toBeNull());
});

test("another row opens in its place, there is only ever one card", () => {
	show(<People />);
	fireEvent.click(row("Lena"));
	click(row("Mila"));
	expect(screen.getAllByTestId("card")).toHaveLength(1);
	screen.getByText("About Mila");
});

test("the arrow keys lead from row to row and out at the top", async () => {
	let left = 0;
	show(<People onLeaveTop={() => left++} />);
	act(() => row("Lena").focus());
	press("ArrowDown");
	await isFocused(row("Jonas"));
	press("ArrowUp");
	await isFocused(row("Lena"));
	expect(left).toBe(0);
	press("ArrowUp");
	expect(left).toBe(1);
});

test("whoever removes the row with the focus goes on beside it", async () => {
	const { rerender } = show(<People />);
	row("Jonas").focus();
	rerender(<People names={["Lena", "Mila"]} />);
	await isFocused(row("Mila"));
	rerender(<People names={["Lena"]} />);
	await isFocused(row("Lena"));
	rerender(<People names={[]} />);
	await isFocused(screen.getByRole("main"));
});

test("whoever opens the next card at once sees nothing of the one before", async () => {
	const still = globalThis.matchMedia;
	const { prototype } = window.Element;
	/** Those that nobody has ended. */
	const running = new Set<{ oncancel?: () => void }>();
	// A phone, with movement.
	Object.assign(globalThis, {
		matchMedia: (query: string) => ({
			...still(query),
			matches: query.includes("width <= 44rem"),
		}),
	});
	prototype.animate = () => {
		const animation: { oncancel?: () => void; cancel(): void } = {
			cancel: () => running.delete(animation) && animation.oncancel?.(),
		};
		running.add(animation);
		return animation as unknown as Animation;
	};
	try {
		show(<People />);
		fireEvent.click(screen.getByRole("button", { name: "Lena" }));
		fireEvent.click(screen.getByRole("button", { name: "Back" }));
		// The card of Lena is still on its way out.
		expect(screen.getAllByText("About Lena")).toHaveLength(1);
		fireEvent.click(screen.getByRole("button", { name: "Jonas" }));
		expect(screen.getByText("About Jonas")).toBeTruthy();
		expect(screen.queryByText("About Lena")).toBeNull();
	} finally {
		Object.assign(globalThis, { matchMedia: still });
		Reflect.deleteProperty(prototype, "animate");
	}
});

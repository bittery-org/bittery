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
import { Chooser, ManyChooser } from "../components/chooser";

afterEach(cleanup);

const vaults = Array.from({ length: 60 }, (_, index) => ({
	value: `vault-${index}`,
	label: `Customer ${index}`,
}));

function OneVault({
	options = vaults,
	first,
	start = null,
	onChoose = () => {},
}: {
	options?: typeof vaults;
	first?: string[];
	start?: string | null;
	onChoose?: (value: string) => void;
}) {
	const [value, setValue] = useState(start);
	return (
		<Chooser
			title="Open a Vault"
			ask="Find a Vault"
			options={options}
			first={first}
			value={value}
			onChoose={(next) => {
				setValue(next);
				onChoose(next);
			}}
			trigger={<button type="button">Vaults</button>}
		/>
	);
}

function SeveralVaults({ onApply }: { onApply: (values: string[]) => void }) {
	const [values, setValues] = useState(["vault-3"]);
	return (
		<ManyChooser
			title="Choose Vaults"
			ask="Find a Vault"
			options={vaults}
			values={values}
			applyLabel="Add"
			createLabel={(name) => `New: ${name}`}
			onApply={(next) => {
				setValues(next);
				onApply(next);
			}}
			trigger={<button type="button">Vaults</button>}
		/>
	);
}

const show = (element: React.ReactElement) =>
	render(element, { wrapper: I18nProvider });

async function open() {
	const trigger = screen.getByRole("button", { name: "Vaults" });
	act(() => trigger.focus());
	fireEvent.click(trigger);
	await screen.findAllByRole("option");
	const input = document.querySelector<HTMLInputElement>("[data-layer] input");
	if (!input) throw new Error("The list has no field for the keys");
	await waitFor(() => expect(document.activeElement === input).toBe(true));
	return input;
}

const highlighted = () =>
	document.querySelector("[role=option][data-highlighted]")?.textContent;
const names = () =>
	screen.queryAllByRole("option").map((option) => option.textContent);
const press = (key: string, more = {}) =>
	fireEvent.keyDown(document.activeElement ?? document.body, { key, ...more });

test("the first one is highlighted as soon as the list opens, and Enter takes it", async () => {
	const chosen: string[] = [];
	show(<OneVault first={["vault-7"]} onChoose={(id) => chosen.push(id)} />);
	await open();
	await waitFor(() => expect(highlighted()).toBe("Customer 7"));
	press("Enter");
	expect(chosen).toEqual(["vault-7"]);
	await waitFor(() => expect(names()).toEqual([]));
});

test("a short list has no search field, but the first one is highlighted too", async () => {
	const chosen: string[] = [];
	show(
		<OneVault
			options={vaults.slice(0, 5)}
			onChoose={(id) => chosen.push(id)}
		/>,
	);
	await open();
	await waitFor(() => expect(highlighted()).toBe("Customer 0"));
	press("ArrowDown");
	await waitFor(() => expect(highlighted()).toBe("Customer 1"));
	press("Enter");
	expect(chosen).toEqual(["vault-1"]);
});

test("typing narrows the list and Enter takes the first hit", async () => {
	const chosen: string[] = [];
	show(<OneVault onChoose={(id) => chosen.push(id)} />);
	const input = await open();
	fireEvent.change(input, { target: { value: "cust 42" } });
	await waitFor(() => expect(names()).toEqual(["Customer 42"]));
	await waitFor(() => expect(highlighted()).toBe("Customer 42"));
	press("Enter");
	expect(chosen).toEqual(["vault-42"]);
});

test("a short form that is typed as a whole comes before every name", async () => {
	const chosen: string[] = [];
	const options = [
		...vaults,
		{ value: "abacus", label: "AB Abacus" },
		{ value: "lindenhof", label: "Lindenhof", alias: "AB" },
	];
	show(<OneVault options={options} onChoose={(id) => chosen.push(id)} />);
	const input = await open();
	fireEvent.change(input, { target: { value: "ab" } });
	await waitFor(() => expect(names()).toEqual(["Lindenhof", "AB Abacus"]));
	await waitFor(() => expect(highlighted()).toBe("Lindenhof"));
	press("Enter");
	expect(chosen).toEqual(["lindenhof"]);
});

test("Escape closes the list, changes nothing and gives the focus back", async () => {
	const chosen: string[] = [];
	show(<OneVault onChoose={(id) => chosen.push(id)} />);
	await open();
	press("Escape");
	await waitFor(() => expect(names()).toEqual([]));
	expect(chosen).toEqual([]);
	await waitFor(() =>
		expect(
			document.activeElement === screen.getByRole("button", { name: "Vaults" }),
		).toBe(true),
	);
});

test("several choices count once the list closes, however it closes", async () => {
	const applied: string[][] = [];
	show(<SeveralVaults onApply={(values) => applied.push(values)} />);
	const input = await open();
	fireEvent.change(input, { target: { value: "customer 42" } });
	await waitFor(() => expect(names()).toEqual(["Customer 42"]));
	press("Enter");
	expect(applied).toEqual([]);
	press("Escape");
	await waitFor(() => expect(applied).toEqual([["vault-3", "vault-42"]]));
});

test("a list that closes unchanged reports nothing", async () => {
	const applied: string[][] = [];
	show(<SeveralVaults onApply={(values) => applied.push(values)} />);
	await open();
	press("Enter", { metaKey: true });
	await waitFor(() => expect(names()).toEqual([]));
	expect(applied).toEqual([]);
});

test("what is not there yet is made by typing it, and the list stays open for more", async () => {
	const applied: string[][] = [];
	show(<SeveralVaults onApply={(values) => applied.push(values)} />);
	const input = await open();
	for (const name of ["Garden", "Boat"]) {
		fireEvent.change(input, { target: { value: name } });
		await screen.findByText(`New: ${name}`);
		press("Enter");
		await waitFor(() => expect(input.value).toBe(""));
	}
	expect(names().slice(0, 3)).toEqual(["Garden", "Boat", "Customer 3"]);
	press("Escape");
	await waitFor(() => expect(applied).toEqual([["vault-3", "Garden", "Boat"]]));
});

test("one new tag with a comma in it is something else than two tags", async () => {
	const applied: string[][] = [];
	const tags = ["Garden", "Boat"].map((name) => ({ value: name, label: name }));
	show(
		<ManyChooser
			title="Tags"
			ask="Find a tag"
			options={tags}
			values={["Garden", "Boat"]}
			applyLabel="Add"
			createLabel={(name) => `New: ${name}`}
			onApply={(values) => applied.push(values)}
			trigger={<button type="button">Vaults</button>}
		/>,
	);
	const input = await open();
	fireEvent.click(screen.getByRole("button", { name: "None" }));
	fireEvent.change(input, { target: { value: "Garden,Boat" } });
	fireEvent.click(screen.getByRole("button", { name: "New: Garden,Boat" }));
	fireEvent.click(screen.getByRole("button", { name: "Add" }));
	expect(applied).toEqual([["Garden,Boat"]]);
});

import { afterEach, expect, test } from "bun:test";
import { cleanup, fireEvent, render, screen } from "@bittery/app/testing";
import { I18nProvider } from "@bittery/i18n/react/browser";
import type { ReactNode } from "react";
import { CodeCard } from "../../src/list/code-card";
import { SaveCard } from "../../src/list/save-card";
import type { LoginToChange } from "../../src/runtime/save-messages";

afterEach(cleanup);

const vault = { color: "teal", icon: "folder", imageUrl: null };
const admin = (title: string, more: Partial<LoginToChange> = {}) => ({
	title,
	userName: "admin",
	vaultName: "Office",
	vault,
	account: null,
	otherPeople: 0,
	...more,
});
const nothing = () => {};

const show = (card: ReactNode) => render(<I18nProvider>{card}</I18nProvider>);
const save = (...logins: LoginToChange[]) =>
	show(
		<SaveCard
			content={{ type: "change", host: "shop.example", logins }}
			hasFailed={false}
			onAnswer={nothing}
			onUnlock={nothing}
			onNew={nothing}
		/>,
	);
const names = () =>
	screen.getAllByRole("radio").map((it) => it.closest("label")?.textContent);

test("two logins with the same user name in one vault are told apart by their titles", () => {
	const logins = [admin("Client North"), admin("Client South")];
	save(...logins);
	expect(names()).toEqual([
		"adminClient North · Office",
		"adminClient South · Office",
	]);
	cleanup();
	show(
		<CodeCard
			content={{
				type: "code",
				host: "shop.example",
				logins,
				step: { type: "confirm", chosen: null },
			}}
			hasFailed={false}
			onRead={nothing}
			onSetUp={nothing}
			onClose={nothing}
		/>,
	);
	expect(names()[1]).toBe("adminClient South · Office");
	// Which website it is about stands there all the same.
	expect(screen.getByTestId("code-card").textContent).toContain("shop.example");
	expect(screen.getByRole("status").textContent).toContain(
		"From now on Bittery fills in the code too.",
	);
});

test("the vaults to choose from are something else to see, and so is the card after them", async () => {
	let news = 0;
	const places = ["Private", "Office"].map((name) => ({
		accountId: "a",
		vaultId: name,
		name,
		vault,
		people: 1,
	}));
	show(
		<SaveCard
			content={{
				type: "save",
				host: "shop.example",
				userName: "admin",
				places,
				suggested: 0,
			}}
			hasFailed={false}
			onAnswer={nothing}
			onUnlock={nothing}
			onNew={() => news++}
		/>,
	);
	fireEvent.click(screen.getByRole("button", { name: /Private/ }));
	const office = await screen.findByRole("option", { name: /Office/ });
	expect(news).toBe(1);
	fireEvent.click(office);
	expect(news).toBe(2);
	expect(screen.getByRole("button", { name: /Office/ })).toBeDefined();
});

test("a single login is named with its vault, and who else sees the change is said when it is chosen", () => {
	save(admin("Client North"));
	const card = () => screen.getByTestId("save-card").textContent;
	expect(card()).toContain("Client North");
	expect(card()).toContain("Office");
	expect(card()).not.toContain("will see this change");
	cleanup();
	save(admin("Client North", { otherPeople: 1 }));
	expect(card()).toContain("1 other person will see this change.");
	cleanup();

	save(
		admin("Client North", { otherPeople: 1 }),
		admin("Client South", { otherPeople: 3 }),
	);
	const said = () => screen.getByRole("status").textContent;
	expect(said()).toBe("Which login do you mean?");
	const [north, south] = screen.getAllByRole("radio");
	fireEvent.click(north as HTMLElement);
	expect(said()).toBe("1 other person will see this change.");
	fireEvent.click(south as HTMLElement);
	expect(said()).toBe("3 other people will see this change.");
});

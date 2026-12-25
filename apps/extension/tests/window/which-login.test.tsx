import { afterEach, expect, test } from "bun:test";
import { cleanup, fireEvent, screen } from "@bittery/app/testing";
import { I18nProvider } from "@bittery/i18n/react/browser";
import { act } from "react";
import { createRoot } from "react-dom/client";
import { CodeCard } from "../../src/list/code-card";
import { SaveCard } from "../../src/list/save-card";
import type { LoginToChange } from "../../src/runtime/save-messages";

afterEach(() => {
	cleanup();
	document.body.replaceChildren();
});

const admin = (title: string, more: Partial<LoginToChange> = {}) => ({
	title,
	userName: "admin",
	vaultName: "Office",
	account: null,
	otherPeople: 0,
	...more,
});
const nothing = () => {};
const really = (act: () => void) => act;

async function show(card: React.ReactNode) {
	const place = document.body.appendChild(document.createElement("div"));
	await act(async () =>
		createRoot(place).render(<I18nProvider>{card}</I18nProvider>),
	);
}
const save = (...logins: LoginToChange[]) =>
	show(
		<SaveCard
			content={{ type: "change", host: "shop.example", logins }}
			hasFailed={false}
			really={really}
			onAnswer={nothing}
			onUnlock={nothing}
		/>,
	);
const names = () =>
	screen.getAllByRole("radio").map((it) => it.closest("label")?.textContent);

test("two logins with the same user name in one vault are told apart by their titles", async () => {
	const logins = [admin("Client North"), admin("Client South")];
	await save(...logins);
	expect(names()).toEqual([
		"Client Northadmin · Office",
		"Client Southadmin · Office",
	]);
	document.body.replaceChildren();
	await show(
		<CodeCard
			content={{
				type: "code",
				host: "shop.example",
				logins,
				step: { type: "confirm", chosen: null },
			}}
			hasFailed={false}
			really={really}
			onRead={nothing}
			onSetUp={nothing}
			onClose={nothing}
		/>,
	);
	expect(names()[1]).toBe("Client Southadmin · Office");
});

test("a single login is named with its vault, and who else sees the change is said when it is chosen", async () => {
	await save(admin("Client North"));
	const card = () => screen.getByTestId("save-card").textContent;
	expect(card()).toContain("Client North");
	expect(card()).toContain("Office");
	expect(screen.getByRole("status").textContent).toBe("");
	document.body.replaceChildren();

	await save(
		admin("Client North", { otherPeople: 1 }),
		admin("Client South", { otherPeople: 3 }),
	);
	const said = () => screen.getByRole("status").textContent;
	const [north, south] = screen.getAllByRole("radio");
	fireEvent.click(north as HTMLElement);
	expect(said()).toBe("1 other person will see this change.");
	fireEvent.click(south as HTMLElement);
	expect(said()).toBe("3 other people will see this change.");
});

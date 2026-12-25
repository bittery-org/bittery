import { afterEach, expect, test } from "bun:test";
import { cleanup, render, screen } from "@bittery/app/testing";
import { I18nProvider } from "@bittery/i18n/react/browser";
import { SaveCard } from "../../src/list/save-card";

afterEach(cleanup);

test("two logins of the same person can be told apart by their titles", () => {
	const login = (title: string) => ({
		account: null,
		title,
		userName: "mira@example.com",
		vaultName: "Personal",
		otherPeople: 0,
	});
	const nothing = () => {};
	render(
		<I18nProvider>
			<SaveCard
				content={{
					type: "change",
					host: "shop.example",
					logins: [login("Shop"), login("Shop for the office")],
				}}
				hasFailed={false}
				really={() => nothing}
				onAnswer={nothing}
				onUnlock={nothing}
			/>
		</I18nProvider>,
	);
	const rows = screen.getAllByRole("radio").map((it) => it.closest("label"));
	expect(rows.map((row) => row?.textContent)).toEqual([
		"mira@example.comShop · Personal",
		"mira@example.comShop for the office · Personal",
	]);
});

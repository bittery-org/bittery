import { expect, test } from "bun:test";
import { fireEvent, render, screen } from "@bittery/app/testing";
import type { PasskeyChoice } from "@bittery/client-runtime/client";
import { I18nProvider } from "@bittery/i18n/react/browser";
import type { ComponentProps } from "react";
import type { PasskeyDecision } from "../../src/runtime/passkey-messages";
import { PasskeyQuestionPage } from "../../src/runtime/passkey-question";

type Props = ComponentProps<typeof PasskeyQuestionPage>;

// The one of the same document as the elements.
Object.assign(globalThis, { AbortController: window.AbortController });

test("the master password that opens the Account with the passkey also proves who sits there", async () => {
	const account = (accountId: string, access: string) => ({
		accountId,
		access,
		displayIdentity: null,
	});
	let session = {
		accountId: "home",
		accounts: [account("home", "unlocked"), account("work", "locked")],
	};
	let sessionChanged = () => {};
	const choice = {
		accountId: "work",
		vaultId: "office",
		itemId: "bank",
		title: "Bank",
		userName: "mira",
		vaultName: "Office",
	} as unknown as PasskeyChoice;
	const client = {
		session: () => ({
			subscribe: (listener: () => void) => {
				sessionChanged = listener;
				return () => {};
			},
			getSnapshot: () => session,
		}),
		items: () => ({
			subscribe: () => () => {},
			getSnapshot: () => ({ state: "loading" }),
		}),
		findPasskeys: async () =>
			session.accounts.every(({ access }) => access === "unlocked")
				? [choice]
				: [],
		quickUnlock: async () => {
			session = {
				...session,
				accounts: session.accounts.map((it) => ({ ...it, access: "unlocked" })),
			};
			sessionChanged();
		},
	} as unknown as Props["client"];
	const decided: PasskeyDecision[] = [];
	const question = {
		asked: {
			origin: "https://bank.example",
			question: {
				kind: "use",
				rpId: "bank.example",
				allowed: [],
				mustVerify: true,
			},
		},
		decide: (decision: PasskeyDecision) => decided.push(decision),
		onWrongPassword: () => {},
	} as unknown as Props["question"];
	render(
		<I18nProvider>
			<PasskeyQuestionPage
				client={client}
				question={question}
				onCancel={() => {}}
			/>
		</I18nProvider>,
	);
	/** Once it can be pressed. */
	const press = async (name: string) =>
		fireEvent.click(
			await screen.findByText(name, { selector: "button:enabled" }),
		);
	const field = () => screen.getByLabelText("Master password");
	await screen.findByRole("button", { name: "Unlock" });
	fireEvent.input(field(), { target: { value: "of both" } });
	await press("Unlock");
	await press("Sign in");
	expect(decided).toEqual([
		{ type: "choose", choice, masterPassword: "of both" },
	]);
});

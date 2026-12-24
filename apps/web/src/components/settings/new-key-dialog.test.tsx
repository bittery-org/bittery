import { afterEach, expect, mock, test } from "bun:test";
import { RuntimeRequestError } from "@bittery/client-runtime/client";
import { QueryClient, QueryClientProvider } from "@tanstack/react-query";
import {
	act,
	cleanup,
	fireEvent,
	render,
	screen,
} from "@testing-library/react";

// The dialog dispatches events and walks the focusable nodes of jsdom's document.
globalThis.Event = window.Event;
globalThis.CustomEvent = window.CustomEvent;
globalThis.NodeFilter = window.NodeFilter;

const calls: string[] = [];
let isPasswordRight = true;
let outcome: () => Promise<unknown>;
const client = {
	prepareAccountKey: async (input: { currentMasterPassword: string }) => {
		calls.push(`prepare ${input.currentMasterPassword}`);
		if (!isPasswordRight)
			throw new RuntimeRequestError("CREDENTIALS_REJECTED", "wrong");
		return "R1-NEW-KEY";
	},
	changeCredentials: (input: { change: { type: string } }) => {
		calls.push(`change ${input.change.type}`);
		return outcome();
	},
	discardAccountSetup: async () => {
		calls.push("discard");
	},
};
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeClient: () => client,
	useRuntimeAccountIdentity: () => ({
		name: "Lena Brandt",
		email: "lena@brandt.example",
	}),
}));
mock.module("@bittery/app", () => ({ downloadKit: async () => {} }));
const i18n = {
	useI18n: () => ({
		m: new Proxy({}, { get: (_target, key) => () => String(key) }),
	}),
};
mock.module("@/providers/i18n-provider", () => i18n);
mock.module("@bittery/i18n/react", () => i18n);
const { RecoveryKeyDialog } = await import("./recovery-key-dialog");

afterEach(() => {
	cleanup();
	calls.length = 0;
	isPasswordRight = true;
});

const press = (name: string) =>
	act(async () => {
		fireEvent.click(screen.getByRole("button", { name }));
	});

async function openAndSubmit(password: string) {
	render(
		<QueryClientProvider client={new QueryClient()}>
			<RecoveryKeyDialog accountId="account-a" replace />
		</QueryClientProvider>,
	);
	await press("settings_recovery_key_regenerate_trigger");
	fireEvent.change(
		screen.getByLabelText(
			"settings_recovery_key_common_field_current_password",
		),
		{ target: { value: password } },
	);
	await press("settings_recovery_key_regenerate_action_generate");
}

const CONFIRM = "settings_recovery_key_regenerate_action_confirm";

test("a wrong master password shows no key", async () => {
	isPasswordRight = false;
	await openAndSubmit("wrong");
	expect(screen.queryByTestId("new-key-value")).toBeNull();
	expect(calls).toEqual(["prepare wrong"]);
});

test("the key counts only once the person confirms that it is saved", async () => {
	outcome = async () => ({ type: "credentialsChanged", unlocked: true });
	await openAndSubmit("right");
	expect(screen.getByTestId("new-key-value").textContent).toBe("R1-NEW-KEY");
	expect(
		screen.getByRole("button", { name: CONFIRM }).hasAttribute("disabled"),
	).toBe(true);

	fireEvent.click(screen.getByRole("checkbox"));
	await press(CONFIRM);

	expect(calls).toEqual(["prepare right", "change recoveryKey", "discard"]);
	expect(screen.queryByRole("dialog")).toBeNull();
});

test("an unknown outcome keeps the key on screen and can be repeated", async () => {
	outcome = async () => {
		throw new RuntimeRequestError("OUTCOME_UNKNOWN", "lost");
	};
	await openAndSubmit("right");
	fireEvent.click(screen.getByRole("checkbox"));
	await press(CONFIRM);
	expect(screen.getByRole("alert").textContent).toBe(
		"settings_recovery_key_common_unknown",
	);
	expect(screen.getByTestId("new-key-value").textContent).toBe("R1-NEW-KEY");

	outcome = async () => ({ type: "credentialsChanged", unlocked: true });
	await press(CONFIRM);
	expect(screen.queryByRole("dialog")).toBeNull();
});

test("an offered Recovery Key opens by itself and can wait", async () => {
	let closed = 0;
	render(
		<QueryClientProvider client={new QueryClient()}>
			<RecoveryKeyDialog accountId="account-a" onClose={() => closed++} />
		</QueryClientProvider>,
	);
	expect(screen.getByRole("dialog").textContent).toContain(
		"settings_recovery_key_offer_description",
	);
	await press("settings_recovery_key_offer_later");
	expect(closed).toBe(1);
	expect(screen.queryByRole("dialog")).toBeNull();
	expect(calls).toEqual(["discard"]);
});

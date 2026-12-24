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

const NEW = "alice@new.example.com";
const calls: string[] = [];
let sendsMail = true;
let isPasswordRight = true;
const client = {
	prepareEmailChange: async (input: { newEmail: string }) => {
		if (!isPasswordRight)
			throw new RuntimeRequestError("CREDENTIALS_REJECTED", "wrong");
		calls.push(`code for ${input.newEmail}`);
		return sendsMail;
	},
	changeCredentials: async (input: { change: { code: string | null } }) => {
		calls.push(`change with ${input.change.code}`);
		if (sendsMail && input.change.code !== "123456")
			throw new RuntimeRequestError("AUTHENTICATION_UNAVAILABLE", "refused");
		return { type: "credentialsChanged", unlocked: true };
	},
};
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeClient: () => client,
}));
const i18n = {
	useI18n: () => ({
		m: new Proxy({}, { get: (_target, key) => () => String(key) }),
	}),
};
mock.module("@/providers/i18n-provider", () => i18n);
mock.module("@bittery/i18n/react", () => i18n);
const { ChangeEmailDialog } = await import("./change-email-dialog");

let changed = 0;
afterEach(() => {
	cleanup();
	calls.length = 0;
	changed = 0;
	sendsMail = true;
	isPasswordRight = true;
});

const press = (name: string) =>
	act(async () => {
		fireEvent.click(screen.getByRole("button", { name }));
	});
const field = (id: string) =>
	document.getElementById(id) as HTMLInputElement | null;
const type = (id: string, value: string) => {
	const input = field(id);
	if (!input) throw new Error(`${id} is missing`);
	fireEvent.change(input, { target: { value } });
};
const SUBMIT = "settings_change_email_dialog_action_submit";

async function openAndSubmit() {
	render(
		<QueryClientProvider client={new QueryClient()}>
			<ChangeEmailDialog
				accountId="account-a"
				currentEmail="alice@example.com"
				onChanged={() => {
					changed += 1;
				}}
			/>
		</QueryClientProvider>,
	);
	await press("settings_change_email_dialog_trigger");
	type("newEmail", NEW);
	type("confirmEmail", NEW);
	type("emailChangePassword", "master password");
	await press(SUBMIT);
}

test("a wrong code keeps everything that was typed, and the right one changes the address", async () => {
	await openAndSubmit();
	expect(changed).toBe(0);

	type("emailChangeCode", "000000");
	await press(SUBMIT);
	expect(field("newEmail")?.value).toBe(NEW);
	expect(field("emailChangePassword")?.value).toBe("master password");
	expect(field("emailChangeCode")?.value).toBe("000000");

	type("emailChangeCode", "123456");
	await press(SUBMIT);
	expect(changed).toBe(1);
	expect(calls).toEqual([
		`code for ${NEW}`,
		"change with 000000",
		"change with 123456",
	]);
});

test("somebody who made a typing error goes back and gets a code for the right address", async () => {
	await openAndSubmit();
	await press("auth_recover_button_back");
	expect(field("emailChangeCode")).toBeNull();

	type("newEmail", "right@example.com");
	type("confirmEmail", "right@example.com");
	await press(SUBMIT);
	expect(field("emailChangeCode")?.value).toBe("");
	expect(calls).toEqual([`code for ${NEW}`, "code for right@example.com"]);
});

test("a Server that sends no mail changes the address at once", async () => {
	sendsMail = false;
	await openAndSubmit();
	expect(calls).toEqual([`code for ${NEW}`, "change with null"]);
	expect(changed).toBe(1);
});

test("a wrong master password asks for no code", async () => {
	isPasswordRight = false;
	await openAndSubmit();
	expect(calls).toEqual([]);
	expect(field("emailChangeCode")).toBeNull();
	expect(field("newEmail")?.value).toBe(NEW);
});

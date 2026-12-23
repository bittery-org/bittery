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
let deletion: () => unknown;
let removal: () => unknown;
const client = {
	deleteAccount: async (input: Record<string, string>) => {
		calls.push(`delete ${Object.values(input).join(" ")}`);
		return deletion();
	},
	removeAccount: async (accountId: string) => {
		calls.push(`remove ${accountId}`);
		return removal();
	},
	selectAccount: (accountId: string | null) => {
		calls.push(`select ${accountId}`);
	},
};
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeClient: () => client,
}));
mock.module("@/providers/i18n-provider", () => ({
	useI18n: () => ({
		m: new Proxy({}, { get: (_target, key) => () => String(key) }),
	}),
}));
mock.module("@/providers/account-runtime-provider", () => ({
	useAccountRuntime: () => ({ manager: { refresh: async () => {} } }),
}));
mock.module("@tanstack/react-router", () => ({
	useNavigate:
		() =>
		async ({ to }: { to: string }) => {
			calls.push(`navigate ${to}`);
		},
}));
mock.module("@/lib/storage", () => ({
	getTransitionalAccountId: async () => "web-account",
	clearActiveAccountData: async (accountId: string) => {
		calls.push(`clear ${accountId}`);
		return { failures: [] };
	},
	forgetWebAccountId: () => {},
}));
const { DeleteAccountDialog } = await import("./delete-account-dialog");

const PHRASE = "settings_delete_account_dialog_confirm_phrase";
const DELETE = "delete account-1 typed alice@example.com";

afterEach(() => {
	cleanup();
	calls.length = 0;
});

const press = (testId: string) =>
	act(async () => {
		fireEvent.click(screen.getByTestId(testId));
	});

const type = (label: RegExp, value: string) =>
	fireEvent.change(screen.getByLabelText(label), { target: { value } });

const openDialog = () =>
	act(async () => {
		fireEvent.click(
			screen.getByRole("button", {
				name: "settings_delete_account_dialog_trigger",
			}),
		);
	});

async function openAndFill() {
	render(
		<QueryClientProvider client={new QueryClient()}>
			<DeleteAccountDialog
				target={{ runtimeAccountId: "account-1", email: "alice@example.com" }}
				onGestureEvent={() => {}}
			/>
		</QueryClientProvider>,
	);
	await openDialog();
	const confirm = screen.getByTestId("delete-account-confirm");
	type(/field_email_label/, "alice@example.com");
	type(/field_confirm_phrase_label/, PHRASE);
	expect(confirm.hasAttribute("disabled")).toBe(true);
	type(/field_password/, "typed");
	expect(confirm.hasAttribute("disabled")).toBe(false);
}

const fails = (code: "CREDENTIALS_REJECTED" | "OUTCOME_UNKNOWN") => () => {
	throw new RuntimeRequestError(code, "refused");
};

test("a refused deletion touches nothing on the device and can be repeated", async () => {
	await openAndFill();
	for (const answer of [
		fails("CREDENTIALS_REJECTED"),
		() => ({ type: "blocked" }),
		() => ({ type: "confirmationEmailMismatch" }),
	]) {
		deletion = answer;
		await press("delete-account-confirm");
		expect(screen.queryByRole("alert")).toBeNull();
	}
	expect(calls).toEqual([DELETE, DELETE, DELETE]);
});

test("an unknown outcome says so, and the same input asks again", async () => {
	await openAndFill();
	deletion = fails("OUTCOME_UNKNOWN");
	await press("delete-account-confirm");
	expect(screen.getByRole("alert").textContent).toBe(
		"settings_delete_account_dialog_unknown",
	);

	deletion = () => ({ type: "deleted", failures: [] });
	await press("delete-account-confirm");

	expect(calls).toEqual([
		DELETE,
		DELETE,
		"clear web-account",
		"select null",
		"navigate /",
	]);
	expect(screen.queryByTestId("delete-account-dialog")).toBeNull();
});

test("what is left on the device is named until it is gone", async () => {
	await openAndFill();
	deletion = () => ({ type: "deleted", failures: ["replica"] });
	removal = () => ({ status: "incomplete", failures: ["platformStorage"] });
	await press("delete-account-confirm");
	const areas = () =>
		screen.getByTestId("delete-account-incomplete-areas").textContent;
	expect(areas()).toBe("teardown_area_replica");
	expect(calls).toEqual([DELETE]);
	expect(screen.queryByTestId("delete-account-clear-browser-data")).toBeNull();

	// Closing the dialog forgets nothing, and the Server is not asked again.
	await press("delete-account-cancel");
	await openDialog();
	expect(areas()).toBe("teardown_area_replica");
	await press("delete-account-confirm");
	expect(areas()).toBe("teardown_area_platform_storage");
	expect(calls).toEqual([DELETE, "remove account-1"]);

	await press("delete-account-clear-browser-data");
	expect(
		screen
			.getByTestId("delete-account-dialog")
			.getAttribute("data-teardown-status"),
	).toBe("browserDataCleared");
	expect(screen.queryByTestId("delete-account-confirm")).toBeNull();
	expect(calls).toEqual([DELETE, "remove account-1", "clear web-account"]);
});

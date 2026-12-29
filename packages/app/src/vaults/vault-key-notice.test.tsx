import { afterEach, describe, expect, mock, test } from "bun:test";
import { RuntimeRequestError } from "@bittery/client-runtime/client";
import { cleanup, fireEvent, render, waitFor } from "@testing-library/react";

globalThis.Event = window.Event;
globalThis.CustomEvent = window.CustomEvent;

let settle: (failure?: Error | object) => void = () => {};
const replaceVaultKey = mock(
	(_input: object) =>
		new Promise<object>((resolve, reject) => {
			settle = (outcome) =>
				outcome instanceof Error
					? reject(outcome)
					: resolve(
							outcome ?? { type: "vaultKeyReplaced", vaultId: "vault-1" },
						);
		}),
);
const client = { replaceVaultKey };
const success = mock((_message: string) => {});
const failed = mock((_message: string) => {});
const ui = await import("@bittery/ui");
mock.module("@bittery/ui", () => ({
	...ui,
	toast: { success, error: failed },
}));
const { toast } = await import("@bittery/ui");
mock.module("../frame/messages", () => ({ useToast: () => toast }));
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeClient: () => client,
	useRuntimeSession: () => ({ accountId: "lena" }),
}));
mock.module("@bittery/i18n/react", () => ({
	useI18n: () => ({
		m: new Proxy({}, { get: (_target, key) => () => String(key) }),
	}),
}));

const { VaultKeyNotice } = await import("./vault-key-notice");

afterEach(() => {
	cleanup();
	for (const spy of [replaceVaultKey, success, failed]) spy.mockClear();
});

const look = mock(() => {});
const member = (userId: string, name: string) => ({
	userId,
	name,
	email: `${userId}@brandt.example`,
	role: "member" as const,
	isYou: false,
});
const vault = {
	accountId: "account-1",
	id: "vault-1",
	needsNewKey: true,
	members: [member("jonas", "Jonas Brandt")],
};

async function replace() {
	const view = render(<VaultKeyNotice vault={vault} onLook={look} />);
	fireEvent.click(
		view.getByRole("button", { name: "vault_key_notice_action_replace" }),
	);
	await waitFor(() => expect(replaceVaultKey).toHaveBeenCalledTimes(1));
	return view;
}

describe("The notice that a Vault needs a new key", () => {
	test("tells the person that it worked although the notice is gone by then", async () => {
		const view = await replace();
		// The Vault is up to date before Core answers, and with that the notice disappears.
		view.unmount();
		settle();
		await waitFor(() =>
			expect(success).toHaveBeenCalledWith("vault_key_notice_toast_replaced"),
		);
	});

	test("a failure can be tried again", async () => {
		const view = await replace();
		settle(new RuntimeRequestError("AUTHENTICATION_UNAVAILABLE", "refused"));
		await waitFor(() =>
			expect(failed).toHaveBeenCalledWith("vault_key_notice_toast_failed"),
		);
		expect(
			view
				.getByRole("button", { name: "vault_key_notice_action_replace" })
				.hasAttribute("disabled"),
		).toBe(false);
	});

	test("entries that do not open are named before the key is replaced", async () => {
		const view = await replace();
		settle({ type: "vaultKeyLeavesUnreadable", vaultId: "vault-1", count: 2 });
		await view.findByText("vault_key_unreadable_description_plural");
		expect(replaceVaultKey).toHaveBeenCalledTimes(1);

		fireEvent.click(view.getByText("vault_key_unreadable_action_confirm"));
		await waitFor(() => expect(replaceVaultKey).toHaveBeenCalledTimes(2));
		expect(replaceVaultKey.mock.calls[1]?.[0]).toMatchObject({
			acceptedUnreadable: 2,
		});
		settle();
		await waitFor(() =>
			expect(success).toHaveBeenCalledWith("vault_key_notice_toast_replaced"),
		);
	});

	test("keeping the key ends the replacement without a message", async () => {
		const view = await replace();
		settle({ type: "vaultKeyLeavesUnreadable", vaultId: "vault-1", count: 1 });
		fireEvent.click(
			await view.findByText("vault_key_unreadable_action_cancel"),
		);
		await waitFor(() =>
			expect(
				view
					.getByRole("button", { name: "vault_key_notice_action_replace" })
					.hasAttribute("disabled"),
			).toBe(false),
		);
		expect(replaceVaultKey).toHaveBeenCalledTimes(1);
		expect(success).not.toHaveBeenCalled();
		expect(failed).not.toHaveBeenCalled();
	});

	test("an interrupted replacement needs no message", async () => {
		const view = await replace();
		settle(new RuntimeRequestError("CANCELLED", "cancelled"));
		await waitFor(() =>
			expect(
				view.getByRole("button", { name: "vault_key_notice_action_replace" }),
			).toBeDefined(),
		);
		expect(failed).not.toHaveBeenCalled();
		expect(success).not.toHaveBeenCalled();
	});

	test("somebody who came in meanwhile is shown before they get the new key", async () => {
		const view = await replace();
		settle(new RuntimeRequestError("VAULT_MEMBERS_CHANGED", "refused"));
		await waitFor(() => expect(look).toHaveBeenCalledTimes(1));

		view.rerender(
			<VaultKeyNotice
				vault={{
					...vault,
					members: [
						...vault.members,
						{ ...member("fremd", "Mila Brandt"), isUnconfirmed: true },
					],
				}}
				onLook={look}
			/>,
		);
		expect(view.queryByText("vault_key_notice_action_replace")).toBeNull();
		fireEvent.click(view.getByText("members_look"));
		expect(look).toHaveBeenCalledTimes(2);
		expect(replaceVaultKey).toHaveBeenCalledTimes(1);
	});
});

import "../../../../../packages/client-runtime/src/testing/jsdom-preload";
import { afterEach, describe, expect, mock, test } from "bun:test";
import { RuntimeRequestError } from "@bittery/client-runtime/client";
import { cleanup, fireEvent, render, waitFor } from "@testing-library/react";
import { withVerifiedRecipientKeys } from "@/lib/recipient-key-verification";

globalThis.Event = window.Event;
globalThis.CustomEvent = window.CustomEvent;

let settle: (failure?: Error) => void = () => {};
const replaceVaultKey = mock(
	(_input: object) =>
		new Promise<object>((resolve, reject) => {
			settle = (failure) =>
				failure
					? reject(failure)
					: resolve({ type: "vaultKeyReplaced", vaultId: "vault-1" });
		}),
);
const session = { state: "unlocked", accountId: "account-1" };
const client = {
	replaceVaultKey,
	recipientKeyScope: async () => ({ scope: "scope" }),
	session: () => ({ getSnapshot: () => session, subscribe: () => () => {} }),
};
const success = mock((_message: string) => {});
const failed = mock((_message: string) => {});
const ui = await import("@bittery/ui");
mock.module("@bittery/ui", () => ({
	...ui,
	toast: { success, error: failed },
}));
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeClient: () => client,
}));
mock.module("@/providers/i18n-provider", () => ({
	useI18n: () => ({
		m: new Proxy({}, { get: (_target, key) => () => String(key) }),
	}),
}));
mock.module("@/providers/recipient-key-verification-provider", () => ({
	useRecipientKeyVerification: () => ({
		run: (
			task: Parameters<typeof withVerifiedRecipientKeys>[2],
			signal?: AbortSignal,
		) =>
			withVerifiedRecipientKeys(client as never, async () => {}, task, signal),
	}),
}));

const { VaultKeyNotice } = await import("./vault-key-notice");

afterEach(() => {
	cleanup();
	for (const spy of [replaceVaultKey, success, failed]) spy.mockClear();
});

async function replace() {
	const view = render(<VaultKeyNotice vaultId="vault-1" members={[]} />);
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
		settle(new Error("refused"));
		await waitFor(() =>
			expect(failed).toHaveBeenCalledWith("vault_key_notice_toast_failed"),
		);
		expect(
			view
				.getByRole("button", { name: "vault_key_notice_action_replace" })
				.hasAttribute("disabled"),
		).toBe(false);
	});

	test("a cancelled verification needs no message", async () => {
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
});

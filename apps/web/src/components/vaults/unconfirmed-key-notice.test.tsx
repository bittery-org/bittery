import "../../../../../packages/client-runtime/src/testing/jsdom-preload";
import { afterEach, describe, expect, mock, test } from "bun:test";
import { RuntimeRequestError } from "@bittery/client-runtime/client";
import { errorText } from "@bittery/client-runtime/presentation";
import { cleanup, fireEvent, render, waitFor } from "@testing-library/react";

globalThis.Event = window.Event;
globalThis.CustomEvent = window.CustomEvent;

const confirmVaultKey = mock(async (_input: object) => {});
const success = mock((_message: string) => {});
const failed = mock((_message: string) => {});
const ui = await import("@bittery/ui");
mock.module("@bittery/ui", () => ({
	...ui,
	toast: { success, error: failed },
}));
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeClient: () => ({ confirmVaultKey }),
}));
mock.module("@/providers/i18n-provider", () => ({
	useI18n: () => ({
		m: new Proxy({}, { get: (_target, key) => () => String(key) }),
	}),
}));

const { UnconfirmedKeyNotice } = await import("./unconfirmed-key-notice");

afterEach(() => {
	cleanup();
	for (const spy of [confirmVaultKey, success, failed]) spy.mockClear();
});

const shown = { accountId: "account-1", vaultId: "vault-1", keyId: "key-2" };

function confirm() {
	const view = render(<UnconfirmedKeyNotice {...shown} />);
	const button = view.getByRole("button", {
		name: "vault_key_unconfirmed_action_confirm",
	});
	fireEvent.click(button);
	return button;
}

describe("The notice about a key that Bittery could not check", () => {
	test("confirms exactly the key that the person was asked about", async () => {
		confirm();
		await waitFor(() =>
			expect(success).toHaveBeenCalledWith(
				"vault_key_unconfirmed_toast_confirmed",
			),
		);
		expect(confirmVaultKey.mock.calls).toEqual([[shown]]);
	});

	test("says that the key changed again, and can be used once more", async () => {
		const replaced = new RuntimeRequestError("VAULT_KEY_SUPERSEDED", "newer");
		confirmVaultKey.mockImplementationOnce(async () => {
			throw replaced;
		});
		const button = confirm();
		await waitFor(() =>
			expect(failed).toHaveBeenCalledWith(errorText(replaced)),
		);
		await waitFor(() => expect(button.hasAttribute("disabled")).toBe(false));
		expect(success).not.toHaveBeenCalled();
	});
});

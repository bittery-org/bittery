import { afterEach, expect, mock, test } from "bun:test";
import { RuntimeRequestError } from "@bittery/client-runtime/client";
import {
	errorText,
	type RuntimeVaultOption,
} from "@bittery/client-runtime/presentation";
import {
	act,
	cleanup,
	fireEvent,
	render,
	screen,
	waitFor,
} from "@testing-library/react";

const confirmVaultKey = mock(async (_input: object) => {});
const said = mock((_message: string) => {});
const failed = mock((_message: string) => {});
const ui = await import("@bittery/ui");
mock.module("@bittery/ui", () => ({
	...ui,
	toast: Object.assign(said, { error: failed }),
}));
const { toast } = await import("@bittery/ui");
mock.module("../frame/messages", () => ({ useToast: () => toast }));
mock.module("@bittery/client-runtime/react", () => ({
	useRuntimeClient: () => ({ confirmVaultKey }),
	useRuntimeAccountIdentity: () => ({ name: "Lena", email: "lena@test" }),
	useRuntimeSession: () => ({ accountId: "lena" }),
}));
mock.module("@bittery/i18n/react", () => ({
	useI18n: () => ({
		m: new Proxy({}, { get: (_target, key) => () => String(key) }),
	}),
}));

const { UnconfirmedKeyNotice } = await import("./unconfirmed-key-notice");
const { VaultKeyTalkProvider } = await import("./vault-key-talk");

afterEach(() => {
	cleanup();
	localStorage.clear();
	for (const spy of [confirmVaultKey, said, failed]) spy.mockClear();
});

const vault = (keyId: string) =>
	({
		id: "vault-1",
		accountId: "account-1",
		name: "House",
		unconfirmedKeyId: keyId,
		members: [
			{ name: "Jonas Brandt", role: "owner", isYou: false },
			{ name: "Lena Brandt", role: "member", isYou: true },
		],
	}) as unknown as RuntimeVaultOption;

const show = (keyId: string) =>
	render(
		<VaultKeyTalkProvider>
			<UnconfirmedKeyNotice vault={vault(keyId)} keyId={keyId} />
		</VaultKeyTalkProvider>,
	);
const click = async (name: string) => {
	// A second tap right after the first one does not count.
	await act(async () => new Promise((resolve) => setTimeout(resolve, 230)));
	fireEvent.click(await screen.findByRole("button", { name }));
};

test("only a clear yes confirms, and exactly the key that the person was asked about", async () => {
	show("key-2");
	await click("key_notice_ask");
	expect(await screen.findByText("key_talk_title")).toBeTruthy();
	expect(confirmVaultKey).not.toHaveBeenCalled();
	await click("key_talk_yes");
	await waitFor(() => expect(said).toHaveBeenCalledWith("key_talk_confirmed"));
	expect(confirmVaultKey.mock.calls).toEqual([
		[{ accountId: "account-1", vaultId: "vault-1", keyId: "key-2" }],
	]);
});

test("a no is remembered and confirms nothing", async () => {
	show("key-3");
	await click("key_notice_ask");
	await click("key_talk_no");
	expect(await screen.findByText("key_talk_refused_title")).toBeTruthy();
	await click("understood");
	expect(await screen.findByText("key_notice_refused")).toBeTruthy();
	expect(confirmVaultKey).not.toHaveBeenCalled();
});

test("when the key has changed again meanwhile, the person reads it and can answer once more", async () => {
	const replaced = new RuntimeRequestError("VAULT_KEY_SUPERSEDED", "newer");
	confirmVaultKey.mockImplementationOnce(async () => {
		throw replaced;
	});
	show("key-4");
	await click("key_notice_ask");
	await click("key_talk_yes");
	await waitFor(() => expect(failed).toHaveBeenCalledWith(errorText(replaced)));
	await click("key_talk_yes");
	await waitFor(() => expect(said).toHaveBeenCalledWith("key_talk_confirmed"));
});

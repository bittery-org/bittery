import { afterEach, expect, mock, test } from "bun:test";
import {
	act,
	cleanup,
	fireEvent,
	render,
	screen,
} from "@testing-library/react";

mock.module("@bittery/i18n/react", () => ({
	useI18n: () => ({
		m: new Proxy({}, { get: (_target, key) => () => String(key) }),
	}),
}));
const { TotpForm } = await import(
	"../components/vault/item-categories/totp-form"
);

let clipboard = "";
let reads = 0;
Object.defineProperty(navigator, "clipboard", {
	configurable: true,
	value: {
		readText: async () => {
			reads += 1;
			return clipboard;
		},
	},
});

afterEach(() => {
	cleanup();
	reads = 0;
});

const settled = () => act(async () => {});
const secret = () =>
	document.getElementById("totpSecret") as HTMLInputElement | null;

// Every letter of an ordinary word can be part of a setup key.
test("opening the form does not take what is on the clipboard", async () => {
	clipboard = "hello";
	render(<TotpForm onSubmit={() => {}} onCancel={() => {}} />);
	await settled();

	expect(reads).toBe(0);
	fireEvent.click(
		screen.getByRole("button", {
			name: "vaults_detail_items_form_totp_action_enter_setup_key_manually",
		}),
	);
	expect(secret()?.value).toBe("");
});

test("pasting takes the setup of an authenticator from the clipboard", async () => {
	clipboard =
		"otpauth://totp/Example:alice?secret=JBSWY3DPEHPK3PXP&issuer=Example";
	render(<TotpForm onSubmit={() => {}} onCancel={() => {}} />);
	fireEvent.click(
		screen.getByRole("button", {
			name: "vaults_detail_items_form_totp_action_paste_from_clipboard",
		}),
	);
	await settled();

	expect(secret()?.value.replaceAll(" ", "")).toBe("JBSWY3DPEHPK3PXP");
	expect((document.getElementById("title") as HTMLInputElement).value).toBe(
		"Example (alice)",
	);
});

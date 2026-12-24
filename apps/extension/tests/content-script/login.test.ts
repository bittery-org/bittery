import { expect, mock, test } from "bun:test";
import { readFileSync } from "node:fs";
import type { DecryptedItem } from "@bittery/shared/types";
import { openPage } from "../page";

const saved: { username: string; password: string }[] = [];
mock.module("../../src/lib/messaging", () => ({
	sendMessage: async () => ({ success: true, unlocked: true }),
}));
mock.module("../../src/content-script/save-prompt", () => ({
	showSavePrompt: (login: { username: string; password: string }) =>
		saved.push(login),
}));
mock.module("../../src/content-script/autofill/prewarm", () => ({
	prewarmOverlay: () => {},
	resetOverlayPrewarm: () => {},
}));
const { fillCredentialItem } = await import(
	"../../src/content-script/autofill/credential"
);
const { detectFields } = await import("../../src/content-script/detection");

const ITEM = {
	url: "https://example.com",
	username: "mira",
	password: "old password",
	totpSecret: "JBSWY3DPEHPK3PXP",
} as DecryptedItem;

const form = (name: string) =>
	readFileSync(`${import.meta.dir}/../lib/forms/${name}.html`, "utf8");
const input = (id: string) => document.getElementById(id) as HTMLInputElement;

test("the old password goes only where the page asks for it", async () => {
	openPage(form("change-password"));
	expect(await fillCredentialItem(ITEM)).toBe(true);
	expect(input("old").value).toBe("old password");
	expect(input("new").value).toBe("");
	expect(input("again").value).toBe("");
});

test("a sign-up gets no login", async () => {
	openPage(form("sign-up-german"));
	expect(await fillCredentialItem(ITEM)).toBe(false);
	expect(input("r1").value + input("r3").value).toBe("");
});

test("a code goes into its single fields", async () => {
	openPage(form("code-in-six-fields"));
	expect(await fillCredentialItem(ITEM)).toBe(true);
	const digits = [1, 2, 3, 4, 5, 6].map((place) => input(`d${place}`).value);
	expect(digits.join("")).toMatch(/^\d{6}$/);
	expect(digits.every((digit) => digit.length === 1)).toBe(true);
});

test("after a change the new password is saved, also once the page is locked", async () => {
	openPage(form("reset-password"));
	detectFields();
	input("password").value = "new password";
	input("password-confirm").value = "new password";
	input("password").disabled = true;
	detectFields();
	document.forms[0]?.dispatchEvent(new Event("submit"));
	await Bun.sleep(0);
	expect(saved).toMatchObject([
		{ username: "mira@example.com", password: "new password" },
	]);
});

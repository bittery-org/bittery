import { afterEach, describe, expect, test } from "bun:test";
import { overwriteGetLocale } from "@bittery/i18n/paraglide/runtime";
import { unsavedChangeText, unsavedReason } from "./unsaved-changes";

afterEach(() => overwriteGetLocale(() => "en"));

describe("why a change was not saved", () => {
	for (const locale of ["en", "de"] as const)
		test(`is said in plain words in ${locale}`, () => {
			overwriteGetLocale(() => locale);
			for (const code of [
				"item_version_conflict",
				"item_trashed",
				"item_not_found",
				"server_is_older",
				"vault_key_unconfirmed",
				"vault_access_denied",
				"target_vault_read_only",
				"vault_has_changed",
				"vault_not_created",
				"limit_reached",
				"invalid_ciphertext",
				"something_newer",
			])
				expect(unsavedReason(code)).toMatch(/^[A-ZÄÖÜ][^_]{15,80}\.$/);
		});

	test("whoever lost the role in a Vault can still open it", () => {
		const code = "vault_access_denied";
		expect(unsavedReason(code, "deleteVault")).toBe(
			"You may no longer manage this vault.",
		);
		expect(unsavedReason(code, "updateItem")).toBe(
			"You no longer have access to this vault.",
		);
	});

	test("names what the person did", () => {
		expect(unsavedChangeText("trashItem")).toBe("Move to trash");
	});
});

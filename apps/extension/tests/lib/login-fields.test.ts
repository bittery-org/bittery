import { expect, test } from "bun:test";
import {
	type FieldMeaning,
	fieldPurposes,
} from "../../src/lib/field-detection/purpose";
import pages from "./login-fields.json";

/** What a Login gives to a field. In one for a new Account nothing is filled in but a new password. */
function useOf(meaning: FieldMeaning | null): string | null {
	switch (meaning?.value) {
		case "username":
			return meaning.purpose === "signUp" ? null : "userName";
		case "currentPassword":
			return "password";
		case "newPassword":
		case "code":
			return meaning.value;
		default:
			return null;
	}
}

// Android reads the same table in `FieldUseTest.kt`, because its rules are written a second time.
for (const { page, words, fields } of pages) {
	test(page, () => {
		const meanings = fieldPurposes({
			words,
			send: "",
			fields: fields.map((field) => ({
				type: "text",
				autocomplete: "",
				maxLength: -1,
				...field,
				isVisible: () => true,
			})),
		});
		expect(meanings.map(useOf)).toEqual(fields.map(({ use }) => use));
	});
}

import { describe, expect, test } from "bun:test";
import {
	getAttachmentRenameInitialValue,
	shouldRenameAttachment,
} from "./item-attachments";

describe("attachment presentation state", () => {
	test("starts rename with the asynchronously loaded decrypted name", () => {
		expect(getAttachmentRenameInitialValue("decrypted.txt")).toBe(
			"decrypted.txt",
		);
	});

	test("does not rename when the loaded decrypted name is unchanged", () => {
		expect(shouldRenameAttachment("decrypted.txt", "decrypted.txt")).toBe(
			false,
		);
	});
});

import { expect, test } from "bun:test";
import { TagAddresses } from "./tag-addresses";

test("the address of a tag says nothing about it, and only the open Account can read it", () => {
	const open = new TagAddresses();
	const word = open.wordFor("Divorce");
	expect(word).not.toContain("Divorce");
	expect(open.wordFor("Divorce")).toBe(word);
	expect(open.wordFor("Taxes")).not.toBe(word);
	expect(open.tagOf(word)).toBe("Divorce");

	// After a Lock there is another one.
	const later = new TagAddresses();
	later.wordFor("Taxes");
	expect(later.tagOf(word)).toBeUndefined();
});

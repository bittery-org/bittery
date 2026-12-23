import { expect, test } from "bun:test";
import { readShareKey } from "./share-link";

test("the key of a share link stands behind the #", () => {
	expect(readShareKey("https://bittery.test/share/token#a+b/c=")).toBe(
		"a+b/c=",
	);
	expect(readShareKey("https://bittery.test/share/token#")).toBeNull();
	expect(readShareKey("https://bittery.test/share/token")).toBeNull();
});

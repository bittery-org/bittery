import { expect, test } from "bun:test";
import { differenceOf } from "../../src/window/difference";

test("only what the page has differently is marked", () => {
	for (const [shown, saved, parts] of [
		[
			"leine-bank-service.example",
			"leine-bank.example",
			["leine-bank", "-service", ".example"],
		],
		["leine-bamk.de", "leine-bank.de", ["leine-ba", "m", "k.de"]],
		["wolkenkiste.com", "wolkenkiste.de", ["wolkenkiste.", "com", ""]],
		// Nothing is there that could be marked.
		["leinebank.de", "leine-bank.de", ["leine", "", "bank.de"]],
		["shop.de", "shop.de", ["shop.de", "", ""]],
		["aa.de", "aaa.de", ["aa", "", ".de"]],
	] as const)
		expect(differenceOf(shown, saved)).toEqual([...parts]);
});

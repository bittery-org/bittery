import { expect, test } from "bun:test";
import { takeAddresses } from "./addresses";

test("a list becomes one address after the other, however it is separated, and each counts once", () => {
	for (const list of [
		"lisa@example.org, tom@example.org,lisa@example.org",
		"lisa@example.org tom@example.org",
		"lisa@example.org\ntom@example.org\n",
		"Lisa@Example.org; tom@example.org;",
	])
		expect(takeAddresses(list)).toEqual({
			addresses: ["lisa@example.org", "tom@example.org"],
			rest: [],
		});
});

test("a list from a mail program loses the names and nothing else", () => {
	for (const list of [
		"Lisa Ohm <lisa@example.org>, Tom Kern <tom@example.org>",
		'"Ohm, Lisa" <lisa@example.org>, "Kern, Tom" <tom@example.org>',
		"Ohm, Lisa <lisa@example.org>; Kern, Tom <tom@example.org>",
	])
		expect(takeAddresses(list)).toEqual({
			addresses: ["lisa@example.org", "tom@example.org"],
			rest: [],
		});
});

test("what is no address stays as it was written", () => {
	expect(takeAddresses("lisa@example.org, tom@example, Mila Brandt")).toEqual({
		addresses: ["lisa@example.org"],
		rest: ["tom@example", "Mila Brandt"],
	});
	expect(takeAddresses("  ")).toEqual({ addresses: [], rest: [] });
});

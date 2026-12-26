import { expect, test } from "bun:test";
import { isEdit } from "../../src/runtime/written";

test("a change counts only with what the person brought along", () => {
	for (const [before, after, piece] of [
		["", "s", "s"],
		["se", "seg", "g"],
		// In the middle, in place of what was marked, taken away, and pasted as a whole.
		["sgel", "segel", "e"],
		["some words", "x", "x"],
		["segel", "sel", ""],
		["segel", "", ""],
		["old", "a pasted one", "a pasted one"],
	] as const)
		expect([before, after, isEdit(before, after, piece)]).toEqual([
			before,
			after,
			true,
		]);
	for (const [before, after, piece] of [
		["", "guess", "s"],
		["", "guesss", "s"],
		["se", "another", ""],
		["seg", "segel", "e"],
		["", "guess", ""],
		["ab", "abab", ""],
	] as const)
		expect([before, after, isEdit(before, after, piece)]).toEqual([
			before,
			after,
			false,
		]);
});

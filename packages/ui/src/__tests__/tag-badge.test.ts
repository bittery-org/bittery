import { describe, expect, test } from "bun:test";
import { getTagColorFromName } from "../components/tag-badge";

/** A tag keeps its colour across releases and clients. */
const EXPECTED_COLORS: ReadonlyArray<readonly [string, string]> = [
	["", "#3b82f6"],
	["work", "#10b981"],
	["personal", "#3b82f6"],
	["finance", "#06b6d4"],
	["tag-with-dashes", "#8b5cf6"],
	["Work", "#10b981"],
	["travail", "#f97316"],
	["社内", "#f97316"],
	["🔐", "#ef4444"],
	["a".repeat(64), "#3b82f6"],
];

describe("getTagColorFromName", () => {
	for (const [name, expected] of EXPECTED_COLORS) {
		test(`${JSON.stringify(name)} -> ${expected}`, () => {
			expect(getTagColorFromName(name)).toBe(expected);
		});
	}
});

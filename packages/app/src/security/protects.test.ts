import { expect, test } from "bun:test";
import type { Item } from "../items/items-provider";
import { protectedBy } from "./protects";
import cases from "./protects.cases.json";

test("says what somebody gets into, the same as Core", () => {
	for (const [title, tags, expected] of cases as [
		string,
		string[],
		string | null,
	][])
		expect([title, protectedBy({ title, tags } as Item) ?? null]).toEqual([
			title,
			expected,
		]);
});

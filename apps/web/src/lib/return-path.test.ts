import { describe, expect, test } from "bun:test";
import { returnPath, returnPathSearch } from "./return-path";

describe("the page to open after unlocking", () => {
	for (const path of [
		"/billing?checkout=success",
		"/vaults/vault_1?itemId=item_1",
		"/vaults/tag/a%2Fb",
		"/vaults/tag/100%25",
		"/invite/token-1",
		"/security?note=https%3A%2F%2Fexample.com",
	])
		test(`keeps ${path} with its search parameters`, () => {
			expect(returnPath(path)).toBe(path);
		});

	for (const elsewhere of [
		undefined,
		7,
		"",
		"vaults",
		"https://evil.example",
		"https:evil.example",
		"javascript:alert(1)",
		"//evil.example",
		"///evil.example",
		"/\\evil.example",
		"\\\\evil.example",
		"/vaults\\..\\",
		"/\t/evil.example",
		"/\n/evil.example",
		" //evil.example",
		"/%2Fevil.example",
		"/%2f%2fevil.example",
		"/%5Cevil.example",
		"/%252Fevil.example",
		"/%25255Cevil.example",
		"%2F%2Fevil.example",
		"/..//evil.example",
		"/%2e%2e//evil.example",
		"/https://evil.example",
		"/https%3A%2F%2Fevil.example",
		"/%zz",
	])
		test(`opens the Dashboard instead of ${JSON.stringify(elsewhere)}`, () => {
			expect(returnPath(elsewhere)).toBeUndefined();
		});

	test("the login page never sees an unsafe or malformed parameter", () => {
		for (const search of [{ redirect: "//evil.example" }, { redirect: 7 }, {}])
			expect(returnPathSearch.parse(search).redirect).toBeUndefined();
		expect(returnPathSearch.parse({ redirect: "/team" }).redirect).toBe(
			"/team",
		);
	});
});

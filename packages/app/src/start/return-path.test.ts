import { describe, expect, test } from "bun:test";
import {
	createMemoryHistory,
	createRootRoute,
	createRoute,
	createRouter,
} from "@tanstack/react-router";
import { returnPath, returnPathSearch } from "./return-path";

describe("the page to open after unlocking", () => {
	for (const path of [
		"/settings?tab=account",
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

	/** What a page reads, because the router keeps every parameter that a route does not replace. */
	const seenByThePage = (requested: string) => {
		const root = createRootRoute();
		const login = createRoute({
			getParentRoute: () => root,
			path: "/login",
			validateSearch: returnPathSearch,
		});
		const router = createRouter({
			routeTree: root.addChildren([login]),
			history: createMemoryHistory({
				initialEntries: [`/login?redirect=${encodeURIComponent(requested)}`],
			}),
		});
		return router.matchRoutes(router.latestLocation).at(-1)?.search;
	};

	test("the login page never sees an unsafe or malformed parameter", () => {
		for (const requested of ["//evil.example", "https://evil.example", "7"])
			expect(seenByThePage(requested)).toEqual({ redirect: undefined });
		expect(seenByThePage("/team")).toEqual({ redirect: "/team" });
	});
});

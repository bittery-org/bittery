import { describe, expect, test } from "bun:test";
import {
	type EntitlementSnapshot,
	evaluateRouteAccess,
	resolveRouteAccess,
} from "./route-guards";

describe("Route guard access evaluation", () => {
	test("redirects cloud users without entitlement to billing", () => {
		const redirect = evaluateRouteAccess({
			routePath: "/security",
			snapshot: {
				mode: "cloud",
				entitlements: { sentinel: false },
			},
			rules: {
				requiresEntitlements: ["sentinel"],
			},
		});

		expect(redirect).toBe("/billing");
	});

	test("redirects self-hosted entitlement failures to home", () => {
		const redirect = evaluateRouteAccess({
			routePath: "/security",
			snapshot: {
				mode: "self-hosted",
				entitlements: { sentinel: false },
			},
			rules: {
				requiresEntitlements: ["sentinel"],
			},
		});

		expect(redirect).toBe("/home");
	});

	test("redirects mode mismatch to home", () => {
		const redirect = evaluateRouteAccess({
			routePath: "/billing",
			snapshot: {
				mode: "self-hosted",
				entitlements: {},
			},
			rules: {
				requiresMode: "cloud",
			},
		});

		expect(redirect).toBe("/home");
	});

	test("allows access when all requirements are met", () => {
		const redirect = evaluateRouteAccess({
			routePath: "/security",
			snapshot: {
				mode: "cloud",
				entitlements: { sentinel: true },
			},
			rules: {
				requiresMode: "cloud",
				requiresEntitlements: ["sentinel"],
			},
		});

		expect(redirect).toBeNull();
	});

	test("allows self-hosted sentinel access when entitled", () => {
		const redirect = evaluateRouteAccess({
			routePath: "/security",
			snapshot: {
				mode: "self-hosted",
				entitlements: { sentinel: true },
			},
			rules: {
				requiresEntitlements: ["sentinel"],
			},
		});

		expect(redirect).toBeNull();
	});
});

describe("Route guard with online-only entitlements", () => {
	const sentinel = { requiresEntitlements: ["sentinel"] as const };
	const entitled: EntitlementSnapshot = {
		mode: "cloud",
		entitlements: { sentinel: true },
	};

	test("offline entitlements make the route unavailable, never allowed or redirected", () => {
		expect(
			resolveRouteAccess({
				routePath: "/security",
				entitlements: { status: "offline" },
				rules: sentinel,
			}),
		).toEqual({ outcome: "unavailable" });
	});

	test("failed entitlements make the route unavailable, never allowed or redirected", () => {
		expect(
			resolveRouteAccess({
				routePath: "/security",
				entitlements: { status: "failed", error: new Error("refused") },
				rules: sentinel,
			}),
		).toEqual({ outcome: "unavailable" });
	});

	test("a locked or still-loading read is unavailable too", () => {
		for (const entitlements of [
			{ status: "locked" as const },
			{ status: "loading" as const },
		]) {
			expect(
				resolveRouteAccess({
					routePath: "/security",
					entitlements,
					rules: { requiresMode: "cloud" },
				}),
			).toEqual({ outcome: "unavailable" });
		}
	});

	test("ready entitlements decide exactly as before", () => {
		expect(
			resolveRouteAccess({
				routePath: "/security",
				entitlements: { status: "ready", data: entitled },
				rules: sentinel,
			}),
		).toEqual({ outcome: "allowed" });
		expect(
			resolveRouteAccess({
				routePath: "/security",
				entitlements: {
					status: "ready",
					data: { mode: "cloud", entitlements: { sentinel: false } },
				},
				rules: sentinel,
			}),
		).toEqual({ outcome: "redirect", to: "/billing" });
	});

	test("a route without rules never waits for entitlements", () => {
		expect(
			resolveRouteAccess({
				routePath: "/home",
				entitlements: { status: "offline" },
				rules: {},
			}),
		).toEqual({ outcome: "allowed" });
	});
});

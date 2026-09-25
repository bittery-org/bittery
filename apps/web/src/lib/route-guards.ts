import type { ServerReadState } from "@bittery/client-runtime/presentation";
import type { EntitlementKey } from "@bittery/shared/billing";

export type DeploymentMode = "cloud" | "self-hosted";
export type GuardRedirectPath = "/billing" | "/home";

export interface EntitlementSnapshot {
	mode: DeploymentMode;
	entitlements: Partial<Record<EntitlementKey, boolean>>;
}

export interface RouteGuardRules {
	requiresMode?: DeploymentMode;
	requiresEntitlements?: readonly EntitlementKey[];
}

interface EvaluateRouteAccessInput {
	routePath: string;
	snapshot: EntitlementSnapshot;
	rules: RouteGuardRules;
}

function getEntitlementFailureRedirect(
	mode: DeploymentMode,
	routePath: string,
): GuardRedirectPath {
	if (mode === "cloud" && routePath !== "/billing") {
		return "/billing";
	}
	return "/home";
}

export function evaluateRouteAccess({
	routePath,
	snapshot,
	rules,
}: EvaluateRouteAccessInput): GuardRedirectPath | null {
	if (rules.requiresMode && snapshot.mode !== rules.requiresMode) {
		return "/home";
	}

	if (!rules.requiresEntitlements?.length) {
		return null;
	}

	for (const entitlement of rules.requiresEntitlements) {
		if (!snapshot.entitlements[entitlement]) {
			return getEntitlementFailureRedirect(snapshot.mode, routePath);
		}
	}

	return null;
}

/**
 * What a guarded route does. `unavailable` is its own outcome: entitlements are online-only,
 * and a route whose entitlements could not be read is neither entered nor redirected as if
 * the Account were unentitled.
 */
export type RouteAccess =
	| { outcome: "allowed" }
	| { outcome: "redirect"; to: GuardRedirectPath }
	| { outcome: "unavailable" };

export function routeNeedsEntitlements(rules: RouteGuardRules): boolean {
	return (
		rules.requiresMode !== undefined ||
		(rules.requiresEntitlements?.length ?? 0) > 0
	);
}

export function resolveRouteAccess({
	routePath,
	entitlements,
	rules,
}: {
	routePath: string;
	entitlements: ServerReadState<EntitlementSnapshot>;
	rules: RouteGuardRules;
}): RouteAccess {
	if (!routeNeedsEntitlements(rules)) return { outcome: "allowed" };
	if (entitlements.status !== "ready") return { outcome: "unavailable" };
	const to = evaluateRouteAccess({
		routePath,
		snapshot: entitlements.data,
		rules,
	});
	return to === null ? { outcome: "allowed" } : { outcome: "redirect", to };
}

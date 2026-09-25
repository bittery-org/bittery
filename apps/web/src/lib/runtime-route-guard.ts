import type { RuntimeBillingEntitlements } from "@bittery/client-runtime/client";
import {
	entitlementsServerRead,
	type ServerReadState,
	settledRuntimeSession,
} from "@bittery/client-runtime/presentation";
import type { QueryClient } from "@tanstack/react-query";
import { redirect } from "@tanstack/react-router";
import { runtimeClient } from "@/lib/crypto";
import {
	type RouteGuardRules,
	resolveRouteAccess,
	routeNeedsEntitlements,
} from "@/lib/route-guards";
import { requireServerRead, settleServerRead } from "@/lib/server-read-guard";
import type { RouterAppContext } from "../routes/__root";

/**
 * The active unlocked Account's entitlements, read through the Runtime with the hook's own
 * query definition and the hook's latest-attempt-wins state (see `settleServerRead`).
 */
export async function readRouteEntitlements(
	queryClient: QueryClient,
): Promise<ServerReadState<RuntimeBillingEntitlements>> {
	// A prerender has no Worker and renders nothing account-scoped.
	if (typeof window === "undefined") return { status: "locked" };
	const session = await settledRuntimeSession(runtimeClient.session());
	const accountId = session.state === "unlocked" ? session.accountId : null;
	if (!accountId) return { status: "locked" };
	return settleServerRead(
		queryClient,
		entitlementsServerRead(runtimeClient, accountId),
		accountId,
	);
}

/** Entitlements a guard must see before deciding; anything short of `ready` is unavailable. */
export async function requireRouteEntitlements(
	queryClient: QueryClient,
): Promise<RuntimeBillingEntitlements> {
	return requireServerRead(await readRouteEntitlements(queryClient));
}

export function createRouteGuard(rules: RouteGuardRules) {
	return async ({
		context,
		location,
	}: {
		context: RouterAppContext;
		location: { pathname: string };
	}) => {
		// A prerender has no Worker; the client decides on hydration.
		if (typeof window === "undefined" || !routeNeedsEntitlements(rules)) return;
		const entitlements = await readRouteEntitlements(context.queryClient);
		const access = resolveRouteAccess({
			routePath: location.pathname,
			entitlements,
			rules,
		});
		if (access.outcome === "unavailable") requireServerRead(entitlements);
		if (access.outcome === "redirect" && location.pathname !== access.to) {
			throw redirect({ to: access.to });
		}
	};
}

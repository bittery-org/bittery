import {
	type RuntimeBillingEntitlements,
	RuntimeRequestError,
} from "@bittery/client-runtime/client";
import {
	deriveServerReadState,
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
import type { RouterAppContext } from "../routes/__root";

/**
 * The active unlocked Account's entitlements, read through the Runtime with the hook's own
 * query definition. The state is derived from the query's latest attempt, exactly as the
 * hook derives it: data cached before a failed refetch is not served.
 */
export async function readRouteEntitlements(
	queryClient: QueryClient,
): Promise<ServerReadState<RuntimeBillingEntitlements>> {
	// A prerender has no Worker and renders nothing account-scoped.
	if (typeof window === "undefined") return { status: "locked" };
	const session = await settledRuntimeSession(runtimeClient.session());
	const accountId = session.state === "unlocked" ? session.accountId : null;
	if (!accountId) return { status: "locked" };
	const query = entitlementsServerRead(runtimeClient, accountId);
	try {
		await queryClient.ensureQueryData(query);
	} catch {
		// The failure is the query's latest attempt; its state carries it.
	}
	const state = queryClient.getQueryState<RuntimeBillingEntitlements>(
		query.queryKey,
	);
	return deriveServerReadState({
		accountId,
		data: state?.data,
		error: state?.error,
	});
}

/**
 * Rejects a navigation whose entitlements are not `ready` the way every Server-read guard
 * does: with the Runtime's error, which `ServerReadRouteError` renders as offline
 * (`CONNECTION_REQUIRED`) or failed. A locked Account goes home, like the role guard.
 */
function rejectUnavailable(
	read: Exclude<
		ServerReadState<RuntimeBillingEntitlements>,
		{ status: "ready" }
	>,
): never {
	switch (read.status) {
		case "locked":
			throw redirect({ to: "/home" });
		case "offline":
			throw new RuntimeRequestError(
				"CONNECTION_REQUIRED",
				"Entitlements need a connection to the Server",
			);
		case "failed":
			throw read.error;
		case "loading":
			throw new RuntimeRequestError(
				"RETRYABLE_TRANSPORT",
				"Entitlements did not settle",
			);
	}
}

/** Entitlements a guard must see before deciding; anything short of `ready` is unavailable. */
export async function requireRouteEntitlements(
	queryClient: QueryClient,
): Promise<RuntimeBillingEntitlements> {
	const read = await readRouteEntitlements(queryClient);
	if (read.status !== "ready") rejectUnavailable(read);
	return read.data;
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
		if (access.outcome === "unavailable" && entitlements.status !== "ready") {
			rejectUnavailable(entitlements);
		}
		if (access.outcome === "redirect" && location.pathname !== access.to) {
			throw redirect({ to: access.to });
		}
	};
}

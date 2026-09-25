import { currentUserQuery } from "@bittery/client-runtime/presentation";
import type { QueryClient } from "@tanstack/react-query";
import { redirect } from "@tanstack/react-router";
import { runtimeClient } from "@/lib/crypto";
import { requireServerRead, settleServerRead } from "@/lib/server-read-guard";

/**
 * Admin and Billing belong to Team owners and admins. The role is Server-only, so it is read
 * through the Runtime's closed `ReadCurrentUser` and shares the sidebar's cache entry. No
 * role is ever assumed: a failed read rejects the navigation with the Runtime's error, and
 * the route's `ServerReadRouteError` renders it as offline-unavailable
 * (`CONNECTION_REQUIRED`) or as failed, with a retry that re-runs this guard.
 */
export async function requireTeamManagerRole(
	queryClient: QueryClient,
): Promise<void> {
	// A prerender has no Worker and renders nothing account-scoped.
	if (typeof window === "undefined") return;
	const session = runtimeClient.session().getSnapshot();
	if (session.state !== "unlocked" || session.accountId === null)
		throw redirect({ to: "/home" });
	const read = await settleServerRead(
		queryClient,
		currentUserQuery(runtimeClient, session.accountId),
		session.accountId,
	);
	const user = requireServerRead(read);
	if (user.role !== "owner" && user.role !== "admin")
		throw redirect({ to: "/team" });
}

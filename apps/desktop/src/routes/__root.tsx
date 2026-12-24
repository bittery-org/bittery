import type { createQueryClient } from "@bittery/app";
import type { RuntimeClient } from "@bittery/client-runtime/client";
import { createRootRouteWithContext, Outlet } from "@tanstack/react-router";

export const Route = createRootRouteWithContext<{
	queryClient: ReturnType<typeof createQueryClient>;
	runtimeClient: RuntimeClient;
}>()({
	component: Outlet,
	// An address that does not exist leads to the start.
	notFoundComponent: () => null,
});

import { createFileRoute } from "@tanstack/react-router";
import { ServerReadRouteError } from "@/components/server-read-route-error";
import { createRouteGuard } from "@/lib/runtime-route-guard";

export const Route = createFileRoute("/_app/security")({
	beforeLoad: createRouteGuard({
		requiresEntitlements: ["sentinel"],
	}),
	errorComponent: ServerReadRouteError,
	head: () => ({
		meta: [{ title: "Sentinel - Bittery" }],
	}),
});

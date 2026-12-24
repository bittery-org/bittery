import { OpenApp, requireUnlocked } from "@bittery/app";
import { createFileRoute, Outlet } from "@tanstack/react-router";
import { z } from "zod";
import { runtimeClient, startRuntime } from "@/lib/runtime";
import { webPlatform } from "@/lib/web-platform";

export const Route = createFileRoute("/_app")({
	// The open Item, on every page: a search shows Items everywhere.
	validateSearch: z.object({ itemId: z.string().optional() }),
	component: () => (
		<OpenApp platform={webPlatform}>
			<Outlet />
		</OpenApp>
	),
	beforeLoad: async ({ location }) => {
		// A prerender has no Worker and renders nothing account-scoped.
		if (typeof window === "undefined") return;
		startRuntime();
		await requireUnlocked(runtimeClient, location);
	},
});

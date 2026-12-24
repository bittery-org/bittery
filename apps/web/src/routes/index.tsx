import { isUnlocked } from "@bittery/app";
import { createFileRoute, redirect } from "@tanstack/react-router";
import { runtimeClient, startRuntime } from "@/lib/runtime";

export const Route = createFileRoute("/")({
	component: () => null,
	beforeLoad: async () => {
		// A prerender has no Worker.
		if (typeof window === "undefined") throw redirect({ to: "/login" });
		startRuntime();
		throw redirect({
			to: (await isUnlocked(runtimeClient)) ? "/vaults" : "/login",
		});
	},
});

import { createFileRoute, redirect } from "@tanstack/react-router";
import { isUnlocked } from "@/lib/runtime-session";

export const Route = createFileRoute("/")({
	component: () => null,
	beforeLoad: async () => {
		// A prerender has no Worker.
		if (typeof window === "undefined") throw redirect({ to: "/login" });
		throw redirect({ to: (await isUnlocked()) ? "/vaults" : "/login" });
	},
});

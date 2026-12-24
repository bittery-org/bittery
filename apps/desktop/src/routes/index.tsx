import { isUnlocked } from "@bittery/app";
import { createFileRoute, redirect } from "@tanstack/react-router";

export const Route = createFileRoute("/")({
	beforeLoad: async ({ context }) => {
		throw redirect({
			to: (await isUnlocked(context.runtimeClient)) ? "/vaults" : "/login",
		});
	},
});

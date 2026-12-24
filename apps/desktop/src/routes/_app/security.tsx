import { createFileRoute, redirect } from "@tanstack/react-router";

/** Until its new page is in `packages/app`. */
export const Route = createFileRoute("/_app/security")({
	beforeLoad: () => {
		throw redirect({ to: "/vaults" });
	},
});

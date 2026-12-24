import { createFileRoute, redirect } from "@tanstack/react-router";

/** Until its new page is in `packages/app`. */
export const Route = createFileRoute("/_app/team")({
	beforeLoad: () => {
		throw redirect({ to: "/vaults" });
	},
});

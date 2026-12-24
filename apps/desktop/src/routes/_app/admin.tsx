import { createFileRoute, redirect } from "@tanstack/react-router";

/** Until its new page is in `packages/app`. */
export const Route = createFileRoute("/_app/admin")({
	validateSearch: ({ tab }: { tab?: unknown }): { tab?: string } =>
		typeof tab === "string" ? { tab } : {},
	beforeLoad: () => {
		throw redirect({ to: "/vaults" });
	},
});

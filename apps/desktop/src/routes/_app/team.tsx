import { TeamPage } from "@bittery/app";
import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/_app/team")({
	/** Whose card is open. */
	validateSearch: ({ person }: { person?: unknown }): { person?: string } =>
		typeof person === "string" ? { person } : {},
	component: TeamPage,
});

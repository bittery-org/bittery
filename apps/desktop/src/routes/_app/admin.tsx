import {
	AdminPage,
	requireTeamManager,
	ServerProblemRoute,
} from "@bittery/app";
import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/_app/admin")({
	/** Which event is open. */
	validateSearch: ({ event }: { event?: unknown }): { event?: string } => ({
		event: typeof event === "string" ? event : undefined,
	}),
	beforeLoad: ({ context }) =>
		requireTeamManager(context.runtimeClient, context.queryClient),
	component: AdminPage,
	errorComponent: ServerProblemRoute,
});

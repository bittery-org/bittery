import {
	AdminPage,
	requireTeamManager,
	ServerProblemRoute,
} from "@bittery/app";
import { m } from "@bittery/i18n/paraglide/messages";
import { createFileRoute } from "@tanstack/react-router";
import { z } from "zod";
import { runtimeClient } from "@/lib/runtime";

export const Route = createFileRoute("/_app/admin/")({
	/** Which event is open. */
	validateSearch: z.object({ event: z.string().optional() }),
	beforeLoad: ({ context }) =>
		requireTeamManager(runtimeClient, context.queryClient),
	component: AdminPage,
	errorComponent: ServerProblemRoute,
	head: () => ({ meta: [{ title: m.admin_meta_title() }] }),
});

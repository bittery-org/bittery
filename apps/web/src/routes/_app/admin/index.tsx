import { AdminPage } from "@bittery/app";
import { m } from "@bittery/i18n/paraglide/messages";
import { createFileRoute } from "@tanstack/react-router";
import { ServerReadRouteError } from "@/components/server-read-route-error";
import { requireTeamManagerRole } from "@/lib/current-user-guard";

export const Route = createFileRoute("/_app/admin/")({
	beforeLoad: ({ context }) => requireTeamManagerRole(context.queryClient),
	component: AdminPage,
	errorComponent: ServerReadRouteError,
	head: () => ({ meta: [{ title: m.admin_meta_title() }] }),
});

import { InvitationPage } from "@bittery/app";
import { m } from "@bittery/i18n/paraglide/messages";
import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/_auth/invite/$token")({
	head: () => ({ meta: [{ title: m.invite_meta_title() }] }),
	component: function Invite() {
		return <InvitationPage token={Route.useParams().token} />;
	},
});

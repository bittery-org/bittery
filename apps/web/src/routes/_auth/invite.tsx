import { InvitationPage } from "@bittery/app";
import { m } from "@bittery/i18n/paraglide/messages";
import { createFileRoute, useLocation } from "@tanstack/react-router";

export const Route = createFileRoute("/_auth/invite")({
	head: () => ({ meta: [{ title: m.invite_meta_title() }] }),
	component: function Invite() {
		// Behind the `#`, because no browser sends that part and so no host writes it down.
		return (
			<InvitationPage token={useLocation({ select: ({ hash }) => hash })} />
		);
	},
});

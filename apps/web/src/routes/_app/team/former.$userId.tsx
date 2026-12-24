import { FormerMemberPage } from "@bittery/app";
import { m } from "@bittery/i18n/paraglide/messages";
import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/_app/team/former/$userId")({
	component: Page,
	head: () => ({ meta: [{ title: m.former_meta_title() }] }),
});

function Page() {
	const { userId } = Route.useParams();
	return <FormerMemberPage key={userId} userId={userId} />;
}

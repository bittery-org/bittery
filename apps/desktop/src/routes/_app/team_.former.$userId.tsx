import { FormerMemberPage } from "@bittery/app";
import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/_app/team_/former/$userId")({
	component: Page,
});

function Page() {
	const { userId } = Route.useParams();
	return <FormerMemberPage key={userId} userId={userId} />;
}

import { TagPage } from "@bittery/app";
import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/_app/vaults/tag/$tagName")({
	component: () => {
		const { tagName } = Route.useParams();
		return <TagPage key={tagName} tag={decodeURIComponent(tagName)} />;
	},
});

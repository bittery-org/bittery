import { TagPage } from "@bittery/app";
import { m } from "@bittery/i18n/paraglide/messages";
import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/_app/vaults/tag/$tagId")({
	component: () => {
		const { tagId } = Route.useParams();
		return <TagPage tagId={tagId} />;
	},
	head: () => ({ meta: [{ title: m.tags_meta_title() }] }),
});

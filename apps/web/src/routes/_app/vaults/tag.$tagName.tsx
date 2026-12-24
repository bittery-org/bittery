import { TagPage } from "@bittery/app";
import { m } from "@bittery/i18n/paraglide/messages";
import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/_app/vaults/tag/$tagName")({
	component: () => {
		const { tagName } = Route.useParams();
		return <TagPage key={tagName} tag={decodeURIComponent(tagName)} />;
	},
	head: () => ({ meta: [{ title: m.tags_meta_title() }] }),
});

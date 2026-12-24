import { LinksPage } from "@bittery/app";
import { m } from "@bittery/i18n/paraglide/messages";
import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/_app/vaults/links")({
	component: LinksPage,
	head: () => ({ meta: [{ title: m.links_meta_title() }] }),
});

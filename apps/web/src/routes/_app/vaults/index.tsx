import { AllItemsPage } from "@bittery/app";
import { m } from "@bittery/i18n/paraglide/messages";
import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/_app/vaults/")({
	component: AllItemsPage,
	head: () => ({ meta: [{ title: m.vaults_page_meta_title() }] }),
});

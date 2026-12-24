import { TrashPage } from "@bittery/app";
import { m } from "@bittery/i18n/paraglide/messages";
import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/_app/vaults/trash")({
	component: TrashPage,
	head: () => ({ meta: [{ title: m.vaults_trash_meta_title() }] }),
});

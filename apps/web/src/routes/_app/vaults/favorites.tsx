import { FavoritesPage } from "@bittery/app";
import { m } from "@bittery/i18n/paraglide/messages";
import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/_app/vaults/favorites")({
	component: FavoritesPage,
	head: () => ({ meta: [{ title: m.vaults_favorites_meta_title() }] }),
});

import { FavoritesPage } from "@bittery/app";
import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/_app/vaults/favorites")({
	component: FavoritesPage,
});

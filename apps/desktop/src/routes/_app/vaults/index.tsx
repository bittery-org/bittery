import { AllItemsPage } from "@bittery/app";
import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/_app/vaults/")({
	component: AllItemsPage,
});

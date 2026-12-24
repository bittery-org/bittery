import { SecurityPage } from "@bittery/app";
import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/_app/security")({
	component: SecurityPage,
});

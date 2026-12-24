import { RecoverPage } from "@bittery/app";
import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/_auth/recover")({
	component: RecoverPage,
});

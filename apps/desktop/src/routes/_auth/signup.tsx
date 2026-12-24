import { SignUpPage } from "@bittery/app";
import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/_auth/signup")({
	component: () => <SignUpPage returnTo={Route.useSearch().redirect} />,
});

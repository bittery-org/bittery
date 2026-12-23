import { createFileRoute, useNavigate } from "@tanstack/react-router";
import SignUpForm from "@/components/sign-up-form";
import { returnPathSearch } from "@/lib/return-path";

export const Route = createFileRoute("/_auth/signup")({
	component: RouteComponent,
	validateSearch: returnPathSearch,
	head: () => ({
		meta: [{ title: "Sign Up - Bittery" }],
	}),
});

function RouteComponent() {
	const navigate = useNavigate();
	const { redirect } = Route.useSearch();

	const invitationToken = redirect?.match(/^\/invite\/(.+)$/)?.[1] || undefined;

	return (
		<SignUpForm
			onSwitchToSignIn={() => {
				if (redirect) {
					navigate({ to: "/login", search: { redirect }, resetScroll: true });
					return;
				}

				navigate({ to: "/login", resetScroll: true });
			}}
			invitationToken={invitationToken}
			redirectTo={redirect}
		/>
	);
}

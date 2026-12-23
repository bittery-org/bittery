import { createFileRoute, useNavigate } from "@tanstack/react-router";
import SignInForm from "@/components/sign-in-form";
import { returnPathSearch } from "@/lib/return-path";

export const Route = createFileRoute("/_auth/login")({
	component: RouteComponent,
	validateSearch: returnPathSearch,
	head: () => ({
		meta: [{ title: "Sign In - Bittery" }],
	}),
});

function RouteComponent() {
	const navigate = useNavigate();
	const { redirect } = Route.useSearch();

	return (
		<SignInForm
			onSwitchToSignUp={() => {
				if (redirect) {
					navigate({ to: "/signup", search: { redirect }, resetScroll: true });
					return;
				}

				navigate({ to: "/signup", resetScroll: true });
			}}
			redirectTo={redirect}
		/>
	);
}

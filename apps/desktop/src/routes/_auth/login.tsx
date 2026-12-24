import { AddAccountPage, LoginPage } from "@bittery/app";
import { createFileRoute, useNavigate } from "@tanstack/react-router";

export const Route = createFileRoute("/_auth/login")({ component: Login });

function Login() {
	const { isAdding, redirect } = Route.useSearch();
	const navigate = useNavigate();
	if (isAdding) return <AddAccountPage />;
	return (
		<LoginPage
			returnTo={redirect}
			onAddAccount={() =>
				void navigate({ to: "/login", search: { isAdding: true } })
			}
		/>
	);
}

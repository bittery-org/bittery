import { LoginPage } from "@bittery/app";
import { m } from "@bittery/i18n/paraglide/messages";
import { createFileRoute } from "@tanstack/react-router";
import { returnPathSearch } from "@/lib/return-path";

export const Route = createFileRoute("/_auth/login")({
	validateSearch: returnPathSearch,
	head: () => ({ meta: [{ title: m.sign_in_meta_title() }] }),
	component: function Login() {
		return <LoginPage returnTo={Route.useSearch().redirect} />;
	},
});

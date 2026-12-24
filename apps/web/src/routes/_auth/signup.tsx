import { SignUpPage } from "@bittery/app";
import { m } from "@bittery/i18n/paraglide/messages";
import { createFileRoute } from "@tanstack/react-router";
import { returnPathSearch } from "@/lib/return-path";

export const Route = createFileRoute("/_auth/signup")({
	validateSearch: returnPathSearch,
	head: () => ({ meta: [{ title: m.sign_up_meta_title() }] }),
	component: function SignUp() {
		return <SignUpPage returnTo={Route.useSearch().redirect} />;
	},
});

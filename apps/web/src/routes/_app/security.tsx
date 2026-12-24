import { SecurityPage } from "@bittery/app";
import { m } from "@bittery/i18n/paraglide/messages";
import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/_app/security")({
	component: SecurityPage,
	head: () => ({ meta: [{ title: m.security_meta_title() }] }),
});

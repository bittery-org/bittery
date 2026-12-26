import { RecoverPage } from "@bittery/app";
import { m } from "@bittery/i18n/paraglide/messages";
import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/_auth/recover")({
	head: () => ({ meta: [{ title: m.recover_meta_title() }] }),
	component: RecoverPage,
});

import { TeamPage } from "@bittery/app";
import { m } from "@bittery/i18n/paraglide/messages";
import { createFileRoute } from "@tanstack/react-router";
import { z } from "zod";

export const Route = createFileRoute("/_app/team/")({
	/** Whose card is open. */
	validateSearch: z.object({ person: z.string().optional() }),
	component: TeamPage,
	head: () => ({ meta: [{ title: m.team_meta_title() }] }),
});

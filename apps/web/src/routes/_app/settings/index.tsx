import { SettingsPage } from "@bittery/app";
import { m } from "@bittery/i18n/paraglide/messages";
import { createFileRoute } from "@tanstack/react-router";
import { z } from "zod";

export const Route = createFileRoute("/_app/settings/")({
	/** The open setting. */
	validateSearch: z.object({ setting: z.string().optional() }),
	component: SettingsPage,
	head: () => ({ meta: [{ title: `${m.settings()} - Bittery` }] }),
});

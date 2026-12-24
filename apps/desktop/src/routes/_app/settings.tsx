import { SettingsPage } from "@bittery/app";
import { createFileRoute } from "@tanstack/react-router";

export const Route = createFileRoute("/_app/settings")({
	/** The open setting. */
	validateSearch: ({ setting }: { setting?: unknown }): { setting?: string } =>
		typeof setting === "string" ? { setting } : {},
	component: () => <SettingsPage />,
});

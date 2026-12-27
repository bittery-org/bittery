import { SettingsPage } from "@bittery/app";
import { createFileRoute } from "@tanstack/react-router";
import { BrowsersLine } from "@/lib/browsers";
import { OutsideLinksSetting } from "@/lib/outside-links";

export const Route = createFileRoute("/_app/settings")({
	/** The open setting. */
	validateSearch: ({
		setting,
	}: {
		setting?: unknown;
	}): { setting?: string } => ({
		setting: typeof setting === "string" ? setting : undefined,
	}),
	component: () => (
		<SettingsPage
			deviceLines={
				<>
					<BrowsersLine />
					<OutsideLinksSetting />
				</>
			}
		/>
	),
});

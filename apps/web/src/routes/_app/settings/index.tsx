import { SettingsPage } from "@bittery/app";
import { m } from "@bittery/i18n/paraglide/messages";
import { createFileRoute } from "@tanstack/react-router";
import { z } from "zod";
import { KeyFingerprint } from "@/components/settings/key-fingerprint";

export const Route = createFileRoute("/_app/settings/")({
	/** The open setting. */
	validateSearch: z.object({ setting: z.string().optional() }),
	component: Settings,
	head: () => ({ meta: [{ title: `${m.settings()} - Bittery` }] }),
});

function Settings() {
	return (
		<SettingsPage
			ownKey={
				<li className="relative p-3">
					<KeyFingerprint />
				</li>
			}
		/>
	);
}

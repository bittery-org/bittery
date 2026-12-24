import { useI18n } from "@bittery/i18n/react";
import { matches } from "@bittery/ui";

export const settingParts = {
	access: "settings-access",
	device: "settings-device",
	data: "settings-data",
	end: "settings-end",
} as const;

/** At the left on the settings: it leads to the parts of the page. */
export function SettingsColumn() {
	const { m } = useI18n();
	const lead = (id: string) =>
		document.getElementById(id)?.scrollIntoView({
			behavior: matches("calm") ? "instant" : "smooth",
		});
	return (
		<aside className="app-column steps-back">
			<nav aria-label={m.settings()} className="pt-1.5">
				{(
					[
						[settingParts.access, m.settings_access()],
						[settingParts.device, m.settings_this_device()],
						[settingParts.data, m.settings_data()],
						[settingParts.end, m.account_delete()],
					] as const
				).map(([id, name]) => (
					<button
						key={id}
						type="button"
						onClick={() => lead(id)}
						className="flex h-8 w-full items-center rounded-full px-2.5 text-ink-soft transition-colors hover:bg-hover hover:text-ink focus-visible:-outline-offset-2"
					>
						{name}
					</button>
				))}
			</nav>
		</aside>
	);
}

import {
	ColorsChoice,
	LanguageLine,
	LockLine,
	SettingLine,
	usePlatform,
} from "@bittery/app/for-extension";
import { Button } from "@bittery/ui";
import { IconArrowUpRight } from "@bittery/ui/icons";
import { useState } from "react";
import {
	chooseTheme,
	readStoredThemePreference,
	type ThemePreference,
} from "@/lib/theme";
import { useI18n } from "@/providers/i18n-provider";
import { useIsInApp } from "./app";
import { Page, Sheet } from "./frame";
import { openWebsite } from "./page";

/** What belongs to this browser. Everything else is in Bittery itself. */
export function Settings({ onBack }: { onBack: () => void }) {
	const { m } = useI18n();
	const { serverUrl } = usePlatform();
	/** Then it looks like the app and locks with it. */
	const isInApp = useIsInApp();
	const [theme, setTheme] = useState(readStoredThemePreference);
	const choose = (next: ThemePreference) => {
		setTheme(next);
		chooseTheme(next);
	};
	return (
		<Page title={m.settings()} onBack={onBack}>
			{/* There is no room for a name and all its choices in one line. */}
			<Sheet className="[&>li]:flex-wrap [&>li]:gap-y-2 [&>li]:py-3">
				{isInApp ? (
					<>
						<SettingLine name={m.window_app_connected()}>
							<span className="text-ink-soft text-small">
								{m.window_app_connected_text()}
							</span>
						</SettingLine>
						<SettingLine name={m.lock_by_itself()}>
							<span className="text-ink-soft text-small">
								{m.window_app_lock()}
							</span>
						</SettingLine>
					</>
				) : (
					<>
						<LockLine noteForNever={m.window_lock_never()} />
						<ColorsChoice value={theme} onChange={choose} />
					</>
				)}
				<LanguageLine />
			</Sheet>
			<Button
				variant="quiet"
				onClick={() => openWebsite(`${serverUrl}/settings`)}
				className="mt-2 self-start"
			>
				<IconArrowUpRight />
				{m.window_all_settings()}
			</Button>
		</Page>
	);
}

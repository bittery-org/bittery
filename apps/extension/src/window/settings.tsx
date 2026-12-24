import {
	ColorsChoice,
	LanguageLine,
	LockLine,
	usePlatform,
} from "@bittery/app/for-extension";
import { Button } from "@bittery/ui";
import { IconArrowUpRight } from "@bittery/ui/icons";
import { useState } from "react";
import {
	applyResolvedTheme,
	readStoredThemePreference,
	resolvePreference,
	type ThemePreference,
	writeStoredThemePreference,
} from "@/lib/theme";
import { useI18n } from "@/providers/i18n-provider";
import { Page, Sheet } from "./frame";
import { openWebsite } from "./page";

/** What belongs to this browser. Everything else is in Bittery itself. */
export function Settings({ onBack }: { onBack: () => void }) {
	const { m } = useI18n();
	const { serverUrl } = usePlatform();
	const [theme, setTheme] = useState(readStoredThemePreference);
	const chooseTheme = (next: ThemePreference) => {
		setTheme(next);
		writeStoredThemePreference(next);
		applyResolvedTheme(resolvePreference(next));
	};
	return (
		<Page title={m.settings()} onBack={onBack}>
			{/* There is no room for a name and all its choices in one line. */}
			<Sheet className="[&>li]:flex-wrap [&>li]:gap-y-2 [&>li]:py-3">
				<LockLine noteForNever={m.window_lock_never()} />
				<ColorsChoice value={theme} onChange={chooseTheme} />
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

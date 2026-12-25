import {
	ColorsChoice,
	LanguageLine,
	LockLine,
	SettingLine,
	useItems,
	usePlatform,
} from "@bittery/app/for-extension";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { Button, IconButton } from "@bittery/ui";
import { IconArrowUpRight, IconX } from "@bittery/ui/icons";
import { useCallback, useEffect, useState } from "react";
import {
	chooseTheme,
	readStoredThemePreference,
	type ThemePreference,
} from "@/lib/theme";
import { useI18n } from "@/providers/i18n-provider";
import { useIsInApp } from "./app";
import { attempt } from "./attempt";
import { Heading, Page, Sheet } from "./frame";
import { hostOf, openWebsite } from "./page";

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
			<QuietWebsites />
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

/** Where somebody said that they never want to be asked. */
function QuietWebsites() {
	const { m } = useI18n();
	const { accountId } = useItems();
	const runtime = useRuntimeClient();
	const [websites, setWebsites] = useState<readonly string[]>([]);
	const look = useCallback(async () => {
		if (accountId === null) return;
		setWebsites(await runtime.quietWebsites(accountId).catch(() => []));
	}, [runtime, accountId]);
	useEffect(() => void look(), [look]);
	if (accountId === null || websites.length === 0) return null;
	const askAgain = (address: string) =>
		attempt(async () => {
			await runtime.setQuietWebsite({ accountId, address, isQuiet: false });
			await look();
		});
	return (
		<>
			<Heading>{m.window_quiet()}</Heading>
			<Sheet>
				{websites.map((address) => (
					<li
						key={address}
						className="flex min-h-11 items-center gap-2 pr-1.5 pl-3 not-first:border-t"
					>
						<span className="min-w-0 flex-1 truncate">{hostOf(address)}</span>
						<IconButton
							label={m.window_quiet_end({ website: hostOf(address) })}
							onClick={() => void askAgain(address)}
						>
							<IconX />
						</IconButton>
					</li>
				))}
			</Sheet>
		</>
	);
}

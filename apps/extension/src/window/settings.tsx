import {
	ColorsChoice,
	LanguageLine,
	LockLine,
	SettingLine,
	useItems,
	usePlatform,
	WebsiteIconsLine,
} from "@bittery/app/for-extension";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, IconButton } from "@bittery/ui";
import { IconArrowUpRight, IconX } from "@bittery/ui/icons";
import { useCallback, useEffect, useState } from "react";
import { hostOf } from "@/lib/address";
import {
	chooseTheme,
	readStoredThemePreference,
	type ThemePreference,
} from "@/lib/theme";
import { useIsInApp } from "./app";
import { attempt } from "./attempt";
import { Heading, Page, Sheet } from "./frame";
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
				<WebsiteIconsLine />
			</Sheet>
			<OwnWebsites />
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

/** What somebody decided for single websites, only in this browser. */
function OwnWebsites() {
	const { m } = useI18n();
	const { accountId } = useItems();
	const runtime = useRuntimeClient();
	const [quiet, setQuiet] = useState<readonly string[]>([]);
	const [signedIn, setSignedIn] = useState<readonly string[]>([]);
	const look = useCallback(async () => {
		if (accountId === null) return;
		setQuiet(await runtime.quietWebsites(accountId).catch(() => []));
		const own = await runtime.serverSignIns(accountId).catch(() => []);
		setSignedIn(own.map(({ website }) => website));
	}, [runtime, accountId]);
	useEffect(() => void look(), [look]);
	if (accountId === null) return null;
	const end = (work: () => Promise<void>) =>
		void attempt(async () => {
			await work();
			await look();
		});
	return (
		<>
			<Websites
				title={m.window_quiet()}
				websites={quiet}
				word={(website) => m.window_quiet_end({ website })}
				onEnd={(address) =>
					end(() =>
						runtime.setQuietWebsite({ accountId, address, isQuiet: false }),
					)
				}
			/>
			<Websites
				title={m.window_server_own()}
				websites={signedIn}
				word={(website) => m.window_server_own_end({ website })}
				onEnd={(address) =>
					end(() =>
						runtime.setServerSignIn({ accountId, address, itemId: null }),
					)
				}
			/>
		</>
	);
}

function Websites({
	title,
	websites,
	word,
	onEnd,
}: {
	title: string;
	websites: readonly string[];
	word: (website: string) => string;
	onEnd: (address: string) => void;
}) {
	if (websites.length === 0) return null;
	return (
		<>
			<Heading>{title}</Heading>
			<Sheet>
				{websites.map((address) => (
					<li
						key={address}
						className="flex min-h-11 items-center gap-2 pr-1.5 pl-3 not-first:border-t"
					>
						<span className="min-w-0 flex-1 truncate">{hostOf(address)}</span>
						<IconButton
							label={word(hostOf(address))}
							onClick={() => onEnd(address)}
						>
							<IconX />
						</IconButton>
					</li>
				))}
			</Sheet>
		</>
	);
}

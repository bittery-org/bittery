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
import { Button, cn, IconButton } from "@bittery/ui";
import { IconArrowUpRight, IconCheck, IconX } from "@bittery/ui/icons";
import { type ReactNode, useCallback, useEffect, useState } from "react";
import { hostOf } from "@/lib/address";
import {
	chooseTheme,
	readStoredThemePreference,
	type ThemePreference,
} from "@/lib/theme";
import { surface } from "@/look/surface";
import { useIsInApp } from "./app";
import { attempt } from "./attempt";
import { Heading, Page } from "./frame";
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
			<Lines className="[&>li>span:first-child]:font-normal [&>li]:flex-wrap [&>li]:gap-x-3 [&>li]:gap-y-2 [&>li]:min-h-12 [&>li]:py-2 [&>li:has([role=radio]~[role=radio]~[role=radio])>span:first-child]:basis-full">
				{isInApp ? (
					<>
						<SettingLine name={m.window_app_connected()}>
							<IconCheck className="text-good" />
							<Below>{m.window_app_connected_text()}</Below>
						</SettingLine>
						<SettingLine name={m.lock_by_itself()}>
							<Below>{m.window_app_lock()}</Below>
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
			</Lines>
			<OwnWebsites />
			<Button
				variant="quiet"
				onClick={() => openWebsite(`${serverUrl}/settings`)}
				className="mx-3.25 my-2.5 self-start"
			>
				<IconArrowUpRight />
				{m.window_all_settings()}
			</Button>
		</Page>
	);
}

/** Lines that belong together, all of them on one surface. */
const Lines = ({
	className,
	children,
}: {
	className?: string;
	children: ReactNode;
}) => (
	<ul className={cn(surface, "mx-3 px-0.5 py-1.5", className)}>{children}</ul>
);

/** Below the name of a setting. */
const Below = ({ children }: { children: ReactNode }) => (
	<span className="-mt-2 basis-full text-ink-soft text-small leading-4.5">
		{children}
	</span>
);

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
			<Lines>
				{websites.map((address) => (
					<li
						key={address}
						className="relative flex min-h-12 items-center gap-3 pr-2 pl-inset before:absolute before:inset-x-inset before:top-0 before:h-px before:bg-line first:before:hidden"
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
			</Lines>
		</>
	);
}

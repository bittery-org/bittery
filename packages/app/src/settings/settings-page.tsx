import { useI18n } from "@bittery/i18n/react";
import { CardList } from "@bittery/ui";
import type { ReactNode } from "react";
import { useFrame } from "../frame/frame-context";
import { NewerAppLink, useNewerApp } from "../frame/old-app-notice";
import { useImport } from "../import/use-import";
import { isLocalServer } from "../local-server";
import { usePlatform } from "../platform";
import { DeleteSetting } from "./delete-setting";
import { DevicesSetting } from "./devices-setting";
import { ExportSetting } from "./export-setting";
import { ImportSetting } from "./import-setting";
import { KitSetting } from "./kit-setting";
import { PasswordSetting } from "./password-setting";
import { PersonSetting } from "./person-setting";
import { SettingGroup } from "./setting-row";
import { settingParts } from "./settings-column";
import { SettingsProvider, useSettings } from "./settings-context";
import {
	BiometricLines,
	ColorsLine,
	LanguageLine,
	LockLine,
	WebsiteIconsLine,
} from "./this-device";
import { TravelSetting } from "./travel-setting";
import { WordsSetting } from "./words-setting";

/** The person, what gives access, what is set in its line, the data, the end. */
export function SettingsPage({
	deviceLines,
}: {
	/** What only this app can do on this Device. */
	deviceLines?: ReactNode;
}) {
	return (
		<SettingsProvider>
			<Page deviceLines={deviceLines} />
		</SettingsProvider>
	);
}

function Page({ deviceLines }: { deviceLines: ReactNode }) {
	const { m } = useI18n();
	const { serverUrl } = usePlatform();
	const { openId, view, close } = useSettings();
	const { focusSearch } = useFrame();
	const importing = useImport();
	const step =
		importing.state.at === "provider" ? undefined : importing.state.at;
	return (
		<CardList
			openId={openId}
			view={openId === "import" ? step : view}
			onClose={close}
			onLeaveTop={focusSearch}
			className="relative pt-1"
		>
			<h1 className="sr-only">{m.settings()}</h1>
			<ul>
				<PersonSetting />
			</ul>
			<SettingGroup id={settingParts.access} heading={m.settings_access()}>
				<PasswordSetting />
				<KitSetting />
				<WordsSetting />
				<DevicesSetting />
			</SettingGroup>
			<SettingGroup id={settingParts.device} heading={m.settings_this_device()}>
				<ColorsLine />
				<LanguageLine />
				<LockLine />
				<BiometricLines />
				{!isLocalServer(serverUrl) && <WebsiteIconsLine />}
				{deviceLines}
			</SettingGroup>
			<SettingGroup id={settingParts.data} heading={m.settings_data()}>
				<ImportSetting importing={importing} />
				<ExportSetting />
				<TravelSetting />
			</SettingGroup>
			<SettingGroup id={settingParts.end}>
				<DeleteSetting />
			</SettingGroup>
			<About />
		</CardList>
	);
}

const SOURCE = "https://github.com/bittery-org/bittery";

/** Bittery is free software, and whoever uses it can find out how it works. */
function About() {
	const { m } = useI18n();
	const { version } = usePlatform();
	const newerApp = useNewerApp();
	const link =
		"rounded-in underline decoration-line-strong underline-offset-[0.1875rem] hover:text-ink";
	return (
		<footer
			data-moves
			className="steps-back flex flex-wrap gap-x-4 gap-y-1 px-inset py-4 text-ink-quiet text-small"
		>
			<span>{version ? `Bittery ${version}` : "Bittery"}</span>
			{newerApp && <NewerAppLink url={newerApp} />}
			<span>{m.about_license()}</span>
			<a
				href={SOURCE}
				target="_blank"
				rel="noopener noreferrer"
				className={link}
			>
				{m.about_source()}
			</a>
			<a
				href={`${SOURCE}/issues`}
				target="_blank"
				rel="noopener noreferrer"
				className={link}
			>
				{m.about_report()}
			</a>
		</footer>
	);
}

import { BackupSetting, SettingsPage } from "@bittery/app";
import { createFileRoute } from "@tanstack/react-router";
import { BrowsersLine } from "@/lib/browsers";
import {
	backUpNow,
	chooseBackupFolder,
	confirmBackup,
	moveServer,
} from "@/lib/native";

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
					<BackupSetting
						choose={(accountId) => chooseBackupFolder({ accountId })}
						confirm={(accountId, key) => confirmBackup({ accountId, key })}
						save={(accountId) => backUpNow({ accountId })}
						move={(accountId) => moveServer({ accountId })}
					/>
				</>
			}
		/>
	),
});

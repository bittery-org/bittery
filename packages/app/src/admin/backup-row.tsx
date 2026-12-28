import { serverReadKey } from "@bittery/client-runtime/presentation";
import { useRuntimeBackupStatus } from "@bittery/client-runtime/react";
import { formatDate } from "@bittery/i18n/format/browser";
import { useI18n } from "@bittery/i18n/react";
import { Avatar, Button, Paper, Row } from "@bittery/ui";
import { IconFileLock } from "@bittery/ui/icons";
import { useQueryClient } from "@tanstack/react-query";
import { isLocalServer } from "../local-server";
import { usePlatform } from "../platform";

export function useBackups() {
	const { m } = useI18n();
	const read = useRuntimeBackupStatus();
	const query = useQueryClient();
	const status = read.status === "ready" ? read.data : null;
	const when = status?.lastBackup ? new Date(status.lastBackup) : null;
	const last =
		when &&
		(when.toDateString() === new Date().toDateString()
			? m.backup_today({ time: formatDate(when, { timeStyle: "short" }) })
			: m.backup_last({
					date: formatDate(when, { dateStyle: "medium", timeStyle: "short" }),
				}));
	const issue = status?.failed
		? m.backup_failed()
		: status?.stale
			? m.backup_stale()
			: "";
	const detail = status
		? [
				status.externalDatabase
					? m.backup_external_database()
					: (last ?? m.backup_none()),
				issue,
				status.externalStorage && m.backup_external_storage(),
				status.externalSecrets && m.backup_external_secrets(),
			]
				.filter(Boolean)
				.join(" ")
		: read.fetching
			? m.door_checking()
			: m.backup_unavailable();
	return {
		status,
		detail,
		fetching: read.fetching,
		refresh: () =>
			query.invalidateQueries({ queryKey: serverReadKey("backups") }),
	};
}

export function BackupRow() {
	const { m } = useI18n();
	const { serverUrl } = usePlatform();
	const { status, detail, fetching, refresh } = useBackups();
	return (
		<Paper aria-label={m.backup_title()}>
			<Row
				id="backups"
				look="tall"
				hasWideActions
				picture={<Avatar sign={<IconFileLock />} />}
				title={m.backup_title()}
				detail={
					<span role="status" className="whitespace-normal">
						{detail}{" "}
						{status &&
							!status.externalDatabase &&
							!status.enabled &&
							(isLocalServer(serverUrl)
								? m.backup_setup_here()
								: m.backup_setup_terminal())}
					</span>
				}
				actions={
					<Button
						className="pointer-events-auto"
						busy={fetching && m.door_checking()}
						onClick={() => void refresh()}
					>
						{m.door_check_again()}
					</Button>
				}
			/>
		</Paper>
	);
}

import { useRuntimeSession } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Button, Field, Input, Still } from "@bittery/ui";
import { IconFileLock } from "@bittery/ui/icons";
import { useState } from "react";
import { useBackups } from "../admin/backup-row";
import { isLocalServer } from "../local-server";
import { useAttempt } from "../outside/use-attempt";
import { usePlatform } from "../platform";
import {
	SettingEnd,
	SettingForm,
	SettingRow,
	SettingText,
} from "./setting-row";

interface Actions {
	choose: (accountId: string) => Promise<boolean>;
	confirm: (accountId: string, key: string) => Promise<void>;
	save: (accountId: string) => Promise<void>;
	move: (accountId: string) => Promise<void>;
}

export function BackupSetting(actions: Actions) {
	return isLocalServer(usePlatform().serverUrl) ? (
		<LocalBackups {...actions} />
	) : null;
}

function LocalBackups(actions: Actions) {
	const { m } = useI18n();
	const { detail, status, refresh } = useBackups();
	return (
		<SettingRow
			id="backups"
			sign={<IconFileLock />}
			name={m.backup_title()}
			state={detail}
		>
			<BackupForm
				actions={actions}
				enabled={status?.enabled ?? false}
				detail={detail}
				available={status !== null && !status.failed}
				refresh={refresh}
			/>
		</SettingRow>
	);
}

function BackupForm({
	actions,
	enabled,
	detail,
	available,
	refresh,
}: {
	actions: Actions;
	enabled: boolean;
	detail: string;
	available: boolean;
	refresh: () => Promise<void>;
}) {
	const { m } = useI18n();
	const session = useRuntimeSession();
	const [confirming, setConfirming] = useState(false);
	const [key, setKey] = useState("");
	const [error, setError] = useState(false);
	const attempt = useAttempt();
	if (session.state !== "unlocked" || !session.accountId) return null;
	const id = session.accountId;
	const pending = session.accounts
		.filter(
			({ displayIdentity }) =>
				displayIdentity && isLocalServer(displayIdentity.serverUrl),
		)
		.reduce(
			(n, a) =>
				n +
				(a.unsentChanges ?? 0) +
				(a.unsavedChanges ?? 0) +
				(a.lostChanges ?? 0),
			0,
		);
	const run = (work: () => Promise<void>) =>
		void attempt.run(async () => {
			setError(false);
			try {
				await work();
			} catch {
				setError(true);
			} finally {
				await refresh();
			}
		});
	const confirm = () => {
		if (!confirming || !key.trim()) return;
		run(async () => {
			setConfirming(false);
			setKey("");
			await actions.confirm(id, key);
		});
	};
	return (
		<SettingForm onSubmit={confirm}>
			<SettingText>{m.backup_explain()}</SettingText>
			<SettingText role="status">
				{attempt.isRunning ? m.backup_working() : detail}
			</SettingText>
			{pending > 0 && (
				<SettingText role="status">
					{m.backup_pending({ count: String(pending) })}
				</SettingText>
			)}
			{error && (
				<p role="alert" className="text-danger-ink">
					{m.backup_action_failed()}
				</p>
			)}
			<Still isStill={attempt.isRunning}>
				{confirming ? (
					<>
						<Field label={m.backup_key()}>
							<Input
								autoFocus
								type="password"
								autoComplete="off"
								value={key}
								onValueChange={setKey}
							/>
						</Field>
						<SettingText>{m.backup_confirm_copy()}</SettingText>
						<SettingEnd>
							<Button
								type="button"
								onClick={() => {
									setConfirming(false);
									setKey("");
								}}
							>
								{m.ui_back()}
							</Button>
							<Button type="submit" variant="main" disabled={!key.trim()}>
								{m.backup_enable()}
							</Button>
						</SettingEnd>
					</>
				) : (
					<>
						{enabled && <SettingText>{m.backup_move_explain()}</SettingText>}
						<SettingEnd>
							{enabled && (
								<Button
									type="button"
									disabled={!available || pending > 0}
									onClick={() => run(() => actions.move(id))}
								>
									{m.backup_move()}
								</Button>
							)}
							<Button
								type="button"
								variant={enabled ? "quiet" : "main"}
								onClick={() =>
									run(async () => setConfirming(await actions.choose(id)))
								}
							>
								{enabled ? m.backup_change() : m.backup_choose()}
							</Button>
							{enabled && (
								<Button
									type="button"
									variant="main"
									onClick={() => run(() => actions.save(id))}
								>
									{m.backup_now()}
								</Button>
							)}
						</SettingEnd>
					</>
				)}
			</Still>
		</SettingForm>
	);
}

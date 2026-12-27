import { useI18n } from "@bittery/i18n/react";
import { Button, Field, Input, Switch } from "@bittery/ui";
import { useState } from "react";
import {
	OutsideForm,
	OutsidePage,
	PageHead,
	QuietLinks,
	quietLink,
} from "./outside-page";
import { useAttempt } from "./use-attempt";

export type RestoreBackup = (
	key: string,
	moving: boolean,
) => Promise<string | null>;

export function RestoreServer({
	restore,
	onBack,
}: {
	restore: RestoreBackup;
	onBack: () => void;
}) {
	const { m } = useI18n();
	const [moving, setMoving] = useState(false);
	const [key, setKey] = useState("");
	const [failed, setFailed] = useState(false);
	const attempt = useAttempt();
	const choose = () =>
		attempt.run(async () => {
			setFailed(false);
			try {
				await restore(key, moving);
			} catch {
				setFailed(true);
			} finally {
				setKey("");
			}
		});
	return (
		<OutsidePage>
			<PageHead title={m.backup_restore()} hasFocus>
				{moving ? m.backup_take_move() : m.backup_recover()}
			</PageHead>
			<OutsideForm testId="restore-backup" onSubmit={choose}>
				<Field
					label={m.backup_key()}
					error={failed ? m.backup_restore_failed() : undefined}
					isTall
				>
					<Input
						type="password"
						autoComplete="off"
						disabled={attempt.isRunning}
						value={key}
						onValueChange={setKey}
					/>
				</Field>
				<div className="flex items-center justify-between gap-4">
					{m.backup_use_move()}
					<Switch
						aria-label={m.backup_use_move()}
						checked={moving}
						onCheckedChange={setMoving}
						disabled={attempt.isRunning}
					/>
				</div>
				<Button
					type="submit"
					variant="main"
					size="wide"
					disabled={!key.trim()}
					busy={attempt.isRunning && m.desktop_setup_busy()}
				>
					{m.backup_choose_file()}
				</Button>
			</OutsideForm>
			<QuietLinks>
				<button
					type="button"
					className={quietLink}
					disabled={attempt.isRunning}
					onClick={onBack}
				>
					{m.ui_back()}
				</button>
			</QuietLinks>
		</OutsidePage>
	);
}

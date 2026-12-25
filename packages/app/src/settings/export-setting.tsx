import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { formatNumber } from "@bittery/i18n/format/browser";
import { useI18n } from "@bittery/i18n/react";
import { Button, Still } from "@bittery/ui";
import { IconDownload, IconFileDown } from "@bittery/ui/icons";
import { useEffect, useRef, useState } from "react";
import {
	createVaultArchive,
	type ExportProgress,
	NO_EXPORT,
} from "../export/vault-archive";
import { useToast } from "../frame/messages";
import { useItems } from "../items/items-provider";
import { saveFile } from "../items/save-file";
import { MasterPasswordField } from "./master-password-field";
import {
	SettingEnd,
	SettingForm,
	SettingRow,
	SettingText,
} from "./setting-row";
import { useSettings } from "./settings-context";
import { isAboutPassword } from "./use-credentials";
import { VaultsField } from "./vaults-field";

export function ExportSetting() {
	const { m } = useI18n();
	const { items } = useItems();
	return (
		<SettingRow
			id="export"
			sign={<IconFileDown />}
			name={m.export_name()}
			state={
				items.length === 1
					? m.export_what_one()
					: m.export_what({ count: formatNumber(items.length) })
			}
		>
			<ExportForm />
		</SettingRow>
	);
}

function ExportForm() {
	const { m } = useI18n();
	const toast = useToast();
	const runtime = useRuntimeClient();
	const { close, finish } = useSettings();
	const { items } = useItems();
	/** `null` is all of them, also the ones that come later. */
	const [vaultIds, setVaultIds] = useState<readonly string[] | null>(null);
	const [progress, setProgress] = useState<ExportProgress | null>(null);
	const [masterPassword, setMasterPassword] = useState("");
	const [error, setError] = useState<string>();
	const attempt = useRef<AbortController | null>(null);
	useEffect(() => () => attempt.current?.abort(), []);

	const count = items.filter(
		({ vaultId }) => vaultIds === null || vaultIds.includes(vaultId),
	).length;
	const download = async () => {
		if (attempt.current) return;
		if (masterPassword === "") return setError(m.master_password_missing());
		const controller = new AbortController();
		attempt.current = controller;
		setProgress(NO_EXPORT);
		try {
			const archive = await createVaultArchive(
				runtime,
				masterPassword,
				setProgress,
				controller.signal,
				vaultIds ?? undefined,
			);
			if (!(await saveFile(archive, `${m.export_file_name()}.bttrx`))) return;
			finish();
			toast(m.export_done());
		} catch (error) {
			if (isAboutPassword(error)) setError(errorText(error));
			else if (!isCancelled(error)) toast.error(errorText(error));
		} finally {
			attempt.current = null;
			setProgress(null);
		}
	};
	return (
		<SettingForm onSubmit={() => void download()} data-testid="export-form">
			<SettingText>
				{count === 1
					? m.export_text_one()
					: m.export_text({ count: formatNumber(count) })}{" "}
				{m.vault_download_is()} <b>{m.vault_download_plain()}</b>
				{m.vault_download_plain_text()}
			</SettingText>
			<Still isStill={progress !== null}>
				<VaultsField
					label={m.vaults()}
					title={m.export_choose()}
					vaultIds={vaultIds}
					onChange={(next) => setVaultIds(next.length > 0 ? next : null)}
				/>
				<MasterPasswordField
					id="export-password"
					isFirst
					value={masterPassword}
					onChange={(next) => {
						setError(undefined);
						setMasterPassword(next);
					}}
					error={error}
				/>
			</Still>
			{progress && progress.totalAttachments > 0 && (
				<p role="status" className="text-ink-quiet text-small tabular-nums">
					{m.vault_download_files({
						done: progress.processedAttachments,
						total: progress.totalAttachments,
					})}
				</p>
			)}
			<SettingEnd>
				<Button onClick={close} className="phone:hidden">
					{m.cancel()}
				</Button>
				<Button
					type="submit"
					variant="main"
					disabled={count === 0}
					busy={progress !== null && m.vault_downloading()}
					data-testid="export-confirm-button"
				>
					<IconDownload />
					{count === 1
						? m.vault_download_one()
						: m.vault_download_many({ count: formatNumber(count) })}
				</Button>
			</SettingEnd>
		</SettingForm>
	);
}

import { formatNumber } from "@bittery/i18n/format/browser";
import { useI18n } from "@bittery/i18n/react";
import { Button, Still } from "@bittery/ui";
import { IconDownload, IconFileDown } from "@bittery/ui/icons";
import { useMemo, useState } from "react";
import { useVaultDownload } from "../export/use-vault-download";
import { useToast } from "../frame/messages";
import { useItems } from "../items/items-provider";
import { MasterPasswordField } from "./master-password-field";
import {
	SettingEnd,
	SettingForm,
	SettingRow,
	SettingText,
} from "./setting-row";
import { useSettings } from "./settings-context";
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
	const { close, finish } = useSettings();
	const { items } = useItems();
	/** `null` is all of them, also the ones that come later. */
	const [vaultIds, setVaultIds] = useState<readonly string[] | null>(null);
	const { download, isRunning, password, status } = useVaultDownload();
	const count = useMemo(
		() =>
			items.filter(
				({ vaultId }) => vaultIds === null || vaultIds.includes(vaultId),
			).length,
		[items, vaultIds],
	);
	const save = async () => {
		const result = await download(m.export_file_name(), vaultIds ?? undefined);
		if (!result) return;
		finish();
		toast(
			result === "large" ? m.export_too_large_for_import() : m.export_done(),
		);
	};
	return (
		<SettingForm onSubmit={() => void save()} data-testid="export-form">
			<SettingText>
				{count === 1
					? m.export_text_one()
					: m.export_text({ count: formatNumber(count) })}{" "}
				{m.vault_download_is()} <b>{m.vault_download_plain()}</b>
				{m.vault_download_plain_text()}
			</SettingText>
			<Still isStill={isRunning}>
				<VaultsField
					label={m.vaults()}
					title={m.export_choose()}
					vaultIds={vaultIds}
					onChange={(next) => setVaultIds(next.length > 0 ? next : null)}
				/>
				<MasterPasswordField id="export-password" isFirst {...password} />
			</Still>
			{status}
			<SettingEnd>
				<Button onClick={close} className="phone:hidden">
					{m.cancel()}
				</Button>
				<Button
					type="submit"
					variant="main"
					disabled={count === 0}
					busy={isRunning && m.vault_downloading()}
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

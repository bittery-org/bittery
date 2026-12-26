import type { RuntimeVaultOption } from "@bittery/client-runtime/presentation";
import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	DialogContent,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@bittery/ui";
import { IconDownload } from "@bittery/ui/icons";
import { useVaultDownload } from "../export/use-vault-download";
import { useToast } from "../frame/messages";
import { useItems } from "../items/items-provider";
import { MasterPasswordField } from "../settings/master-password-field";
import { VaultSign } from "./vault-look";

/** Saves one Vault with its files as a file that anybody can read who has it. */
export function DownloadVaultDialog({
	vault,
	onClose,
}: {
	vault: RuntimeVaultOption;
	onClose: () => void;
}) {
	const { m } = useI18n();
	const toast = useToast();
	const count = useItems().countIn.get(vault.id) ?? 0;
	const { download, isRunning, password, status } = useVaultDownload();
	const save = async () => {
		const result = await download(fileNameOf(vault.name), [vault.id]);
		if (!result) return;
		toast(
			result === "large"
				? m.export_too_large_for_import()
				: m.vault_downloaded({ vault: vault.name }),
		);
		onClose();
	};
	return (
		<DialogContent
			className="w-[min(41rem,100%-2rem)]"
			data-testid="download-vault-dialog"
		>
			<form
				method="post"
				noValidate
				className="contents"
				onSubmit={(event) => {
					event.preventDefault();
					void save();
				}}
			>
				<DialogHeader>
					<div className="flex items-center gap-3 phone:h-15">
						<VaultSign vault={vault} look="tile" className="-my-1 size-8" />
						<DialogTitle className="min-w-0 truncate">
							{m.vault_download_title({ vault: vault.name })}
						</DialogTitle>
					</div>
				</DialogHeader>
				<p className="text-pretty text-ink-soft phone:flex-1">
					{count === 1
						? m.vault_download_text_one()
						: m.vault_download_text({ count })}{" "}
					{m.vault_download_is()}{" "}
					<b className="font-medium text-ink">{m.vault_download_plain()}</b>
					{m.vault_download_plain_text()}
				</p>
				<MasterPasswordField id="download-vault-password" {...password} />
				{status}
				<DialogFooter>
					<Button onClick={onClose} className="phone:hidden">
						{m.cancel()}
					</Button>
					<Button
						variant="main"
						disabled={count === 0}
						busy={isRunning && m.vault_downloading()}
						type="submit"
						data-testid="download-vault-button"
					>
						<IconDownload />
						{count === 1
							? m.vault_download_one()
							: m.vault_download_many({ count })}
					</Button>
				</DialogFooter>
			</form>
		</DialogContent>
	);
}

/** A name can hold what no file system takes. */
const fileNameOf = (name: string) =>
	name
		.replace(/[\\/:*?"<>|]+/g, " ")
		.replace(/\s+/g, " ")
		.trim() || "bittery";

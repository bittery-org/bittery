import {
	errorText,
	isCancelled,
	type RuntimeVaultOption,
} from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	DialogContent,
	DialogFooter,
	DialogHeader,
	DialogTitle,
} from "@bittery/ui";
import { IconDownload } from "@bittery/ui/icons";
import { useEffect, useRef, useState } from "react";
import {
	createVaultArchive,
	type ExportProgress,
	NO_EXPORT,
} from "../export/vault-archive";
import { useToast } from "../frame/messages";
import { useItems } from "../items/items-provider";
import { saveFile } from "../items/save-file";
import { MasterPasswordField } from "../settings/master-password-field";
import { isAboutPassword } from "../settings/use-credentials";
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
	const runtime = useRuntimeClient();
	const { items } = useItems();
	const count = items.filter(({ vaultId }) => vaultId === vault.id).length;
	const [progress, setProgress] = useState<ExportProgress | null>(null);
	const [masterPassword, setMasterPassword] = useState("");
	const [error, setError] = useState<string>();
	const attempt = useRef<AbortController | null>(null);
	useEffect(() => () => attempt.current?.abort(), []);

	const download = async () => {
		if (attempt.current) return;
		if (masterPassword === "") return setError(m.master_password_missing());
		const controller = new AbortController();
		attempt.current = controller;
		setProgress({ ...NO_EXPORT, stage: "fetching" });
		try {
			const archive = await createVaultArchive(
				runtime,
				masterPassword,
				setProgress,
				controller.signal,
				[vault.id],
			);
			if (!(await saveFile(archive, `${fileNameOf(vault.name)}.bttrx`))) return;
			toast(m.vault_downloaded({ vault: vault.name }));
			onClose();
		} catch (error) {
			if (isAboutPassword(error)) setError(errorText(error));
			else if (!isCancelled(error)) toast.error(errorText(error));
		} finally {
			attempt.current = null;
			setProgress(null);
		}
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
					void download();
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
				<MasterPasswordField
					id="download-vault-password"
					value={masterPassword}
					onChange={(next) => {
						setError(undefined);
						setMasterPassword(next);
					}}
					error={error}
				/>
				{progress && progress.totalAttachments > 0 && (
					<p role="status" className="text-ink-quiet text-small tabular-nums">
						{m.vault_download_files({
							done: progress.processedAttachments,
							total: progress.totalAttachments,
						})}
					</p>
				)}
				<DialogFooter>
					<Button onClick={onClose} className="phone:hidden">
						{m.cancel()}
					</Button>
					<Button
						variant="main"
						disabled={count === 0}
						busy={progress !== null && m.vault_downloading()}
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

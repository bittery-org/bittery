import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { useEffect, useRef, useState } from "react";
import { useToast } from "../frame/messages";
import { saveFile } from "../items/save-file";
import { isAboutPassword } from "../settings/use-credentials";
import {
	createVaultArchive,
	type ExportProgress,
	NO_EXPORT,
} from "./vault-archive";

/** A form that saves Vaults as a file: its master password, how far it is, and one download at a time. */
export function useVaultDownload() {
	const { m } = useI18n();
	const toast = useToast();
	const runtime = useRuntimeClient();
	const [progress, setProgress] = useState<ExportProgress | null>(null);
	const [masterPassword, setMasterPassword] = useState("");
	const [error, setError] = useState<string>();
	const attempt = useRef<AbortController | null>(null);
	// Whoever closes the form stops it.
	useEffect(() => () => attempt.current?.abort(), []);

	/** Whether the file is saved. Without `vaultIds` all of them go into it. */
	const download = async (
		name: string,
		vaultIds?: readonly string[],
	): Promise<false | "saved" | "large"> => {
		if (attempt.current) return false;
		if (masterPassword === "") {
			setError(m.master_password_missing());
			return false;
		}
		const controller = new AbortController();
		attempt.current = controller;
		setProgress(NO_EXPORT);
		try {
			let large = false;
			const archive = await createVaultArchive(
				runtime,
				masterPassword,
				(current) => {
					large = !!current.exceedsImportLimit;
					setProgress(current);
				},
				controller.signal,
				vaultIds,
			);
			if (!(await saveFile(archive, `${name}.bttrx`))) return false;
			return large ? "large" : "saved";
		} catch (error) {
			if (isAboutPassword(error)) setError(errorText(error));
			else if (!isCancelled(error)) toast.error(errorText(error));
			return false;
		} finally {
			attempt.current = null;
			setProgress(null);
		}
	};
	return {
		download,
		isRunning: progress !== null,
		/** For the field of the master password. */
		password: {
			value: masterPassword,
			onChange: (next: string) => {
				setError(undefined);
				setMasterPassword(next);
			},
			error,
		},
		/** How many files are done. */
		status: progress && progress.totalAttachments > 0 && (
			<p role="status" className="text-ink-quiet text-small tabular-nums">
				{m.vault_download_files({
					done: progress.processedAttachments,
					total: progress.totalAttachments,
				})}
			</p>
		),
	};
}

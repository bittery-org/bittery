import {
	errorText,
	observeAccountDeparture,
} from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeItems,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { useCallback, useEffect, useRef, useState } from "react";
import {
	createVaultArchive,
	type ExportProgress,
	NO_EXPORT,
} from "@/lib/runtime-vault-export";

/** One export at a time. The finished file goes with the dialog, and when the Account is locked or left. */
export function useVaultExport() {
	const runtime = useRuntimeClient();
	const session = useRuntimeSession();
	const accountId = session.state === "unlocked" ? session.accountId : null;
	useRuntimeItems(accountId);
	const [progress, setProgress] = useState<ExportProgress>(NO_EXPORT);
	const [error, setError] = useState<string | null>(null);
	const attempt = useRef<AbortController | null>(null);
	const archive = useRef<Blob | null>(null);
	const reset = useCallback(() => {
		attempt.current?.abort();
		attempt.current = null;
		archive.current = null;
		setProgress(NO_EXPORT);
		setError(null);
	}, []);
	useEffect(() => {
		const release = observeAccountDeparture(runtime, accountId, reset);
		return () => {
			release();
			reset();
		};
	}, [runtime, accountId, reset]);
	const startExport = useCallback(async () => {
		reset();
		const controller = new AbortController();
		attempt.current = controller;
		setProgress({ ...NO_EXPORT, stage: "fetching" });
		const { signal } = controller;
		try {
			const report = (next: ExportProgress) => {
				if (!signal.aborted) setProgress(next);
			};
			const built = await createVaultArchive(runtime, report, signal);
			if (!signal.aborted) archive.current = built;
		} catch (failure) {
			if (signal.aborted) return;
			setError(errorText(failure));
			setProgress({ ...NO_EXPORT, stage: "error" });
		}
	}, [runtime, reset]);
	const downloadArchive = useCallback(() => {
		if (archive.current === null) return;
		const url = URL.createObjectURL(archive.current);
		const anchor = document.createElement("a");
		anchor.href = url;
		anchor.download = "bittery-export.bttrx";
		anchor.click();
		URL.revokeObjectURL(url);
	}, []);
	return { progress, error, reset, startExport, downloadArchive };
}

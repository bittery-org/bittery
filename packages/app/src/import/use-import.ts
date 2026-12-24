import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { plain } from "@bittery/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import { useItems } from "../items/items-provider";
import type { ImportProviderId } from "./formats";
import {
	type ImportProgress,
	type ImportReport,
	ImportRun,
} from "./import-run";
import { importErrorText, nameOfVault } from "./import-texts";
import { type FoundExport, readExport } from "./read-export";

/** Where the Items of each Vault of the file go. `null` is a new Vault with its name. */
export type Targets = Readonly<Record<string, string | null>>;

export type ImportState =
	| { at: "provider" }
	| {
			at: "file";
			providerId: ImportProviderId;
			isReading?: boolean;
			error?: string;
	  }
	| {
			at: "found";
			providerId: ImportProviderId;
			found: FoundExport;
			targets: Targets;
	  }
	| { at: "running"; progress: ImportProgress; isHeld: boolean }
	| { at: "done"; report: ImportReport };

const BEGIN: ImportState = { at: "provider" };

/**
 * One import from the choice of the app until everything is there. It belongs to the page, so somebody can
 * close its card meanwhile. Leaving the page forgets what is not saved yet.
 */
export function useImport() {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const { accountId, sortedVaults } = useItems();
	const [state, setState] = useState<ImportState>(BEGIN);
	const run = useRef<ImportRun | null>(null);
	const left = useRef<AbortController>(null);
	useEffect(() => {
		const controller = new AbortController();
		left.current = controller;
		return () => controller.abort();
	}, []);

	const reset = useCallback(() => setState(BEGIN), []);
	const read = async (file: File, providerId: ImportProviderId) => {
		setState({ at: "file", providerId, isReading: true });
		const signal = left.current?.signal;
		try {
			const found = await readExport(file, providerId);
			if (signal?.aborted) return;
			for (const vault of found.vaults) vault.name = nameOfVault(vault, m);
			setState({
				at: "found",
				providerId,
				found,
				targets: Object.fromEntries(
					found.vaults.map(({ id, name }) => [id, sameName(name)]),
				),
			});
		} catch (error) {
			if (signal?.aborted) return;
			setState({ at: "file", providerId, error: importErrorText(error, m) });
		}
	};
	/** Whoever has a Vault with this name already means that one. */
	const sameName = (name: string): string | null =>
		sortedVaults.find(
			(vault) => vault.writable && plain(vault.name) === plain(name),
		)?.id ?? null;

	const go = async () => {
		const signal = left.current?.signal;
		const current = run.current;
		if (!current || !signal) return;
		const show = (isHeld: boolean) => {
			if (!signal.aborted)
				setState({ at: "running", progress: current.progress, isHeld });
		};
		show(false);
		try {
			const report = await current.go(signal, () => show(false));
			if (report === null) return show(true);
			run.current = null;
			setState({ at: "done", report });
		} catch (error) {
			if (!signal.aborted) throw error;
		}
	};
	const start = () => {
		if (state.at !== "found" || accountId === null) return;
		run.current = new ImportRun(
			runtime,
			accountId,
			state.found.vaults.map(({ id, name, items }) => ({
				name,
				vaultId: state.targets[id] ?? null,
				items,
			})),
		);
		void go();
	};

	return {
		state,
		read,
		start,
		hold: () => run.current?.hold(),
		goOn: () => void go(),
		choose: (providerId: ImportProviderId) =>
			setState({ at: "file", providerId }),
		setTarget: (sourceId: string, vaultId: string | null) =>
			setState((current) =>
				current.at === "found"
					? {
							...current,
							targets: { ...current.targets, [sourceId]: vaultId },
						}
					: current,
			),
		/** One step back, or to the beginning. */
		back: () =>
			setState((current) =>
				current.at === "found"
					? { at: "file", providerId: current.providerId }
					: BEGIN,
			),
		reset,
	};
}

export type Importing = ReturnType<typeof useImport>;

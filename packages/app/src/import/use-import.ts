import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { plain } from "@bittery/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import { useItems } from "../items/items-provider";
import type { ImportProviderId } from "./formats";
import {
	type BegunImport,
	begunImports,
	forgetImport,
	hashOf,
	rememberImport,
} from "./import-memory";
import {
	type ImportProgress,
	type ImportReport,
	ImportRun,
} from "./import-run";
import { importErrorText, nameOfVault } from "./import-texts";
import { type FoundExport, type FoundVault, readExport } from "./read-export";
import { withoutShortForm } from "./short-forms";

/** Where the Items of each Vault of the file go. `null` is a new Vault with its name. */
export type Targets = Readonly<Record<string, string | null>>;

/** A Vault of the file whose titles begin with a short form, and what the person makes of it. */
export interface Suggestion {
	vault: FoundVault;
	/** Without a change it is the one that was found. */
	shortForm: string;
	/** It goes from the titles to the Vault. */
	isOn: boolean;
}

interface Found {
	providerId: ImportProviderId;
	hash: string;
	found: FoundExport;
	targets: Targets;
	suggestions: readonly Suggestion[];
}

export type ImportState =
	| { at: "provider" }
	| {
			at: "file";
			providerId: ImportProviderId;
			isReading?: boolean;
			error?: string;
	  }
	| ({ at: "found" } & Found)
	/** One question for all short forms. */
	| ({ at: "shortForms" } & Found)
	| {
			at: "running";
			progress: ImportProgress;
			isHeld: boolean;
			/** It began before this page was open, and nobody has gone on yet. */
			isFromBefore?: boolean;
	  }
	| { at: "done"; report: ImportReport; isShared: boolean };

const BEGIN: ImportState = { at: "provider" };

/**
 * One import from the choice of the app until everything is there. It belongs to the page, so somebody can
 * close its card meanwhile. If the page closes too, the same file goes on where it stopped.
 */
export function useImport() {
	const { m } = useI18n();
	const runtime = useRuntimeClient();
	const { accountId, sortedVaults, vaultById } = useItems();
	const [state, setState] = useState<ImportState>(BEGIN);
	const run = useRef<{
		run: ImportRun;
		found: Found;
	} | null>(null);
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
			const [exported, hash] = await Promise.all([
				readExport(file, providerId),
				hashOf(file),
			]);
			if (signal?.aborted || accountId === null) return;
			for (const vault of exported.vaults) vault.name = nameOfVault(vault, m);
			const targets = Object.fromEntries(
				exported.vaults.map(({ id, name }) => [id, sameName(name)]),
			);
			const found: Found = {
				providerId,
				hash,
				found: exported,
				targets,
				suggestions: exported.vaults.flatMap((vault) =>
					vault.shortForm
						? [{ vault, shortForm: vault.shortForm.shortForm, isOn: true }]
						: [],
				),
			};
			const begun = begunImports(accountId).find(
				(each) =>
					each.hash === hash &&
					each.total === exported.itemCount &&
					each.parts.length === exported.vaults.length,
			);
			if (!begun) return setState({ at: "found", ...found });
			run.current = { run: makeRun(found, begun), found };
			setState({
				at: "running",
				progress: run.current.run.progress,
				isHeld: true,
				isFromBefore: true,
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

	/** A Vault that is there already keeps its short form, and only who manages it can give it one. */
	const canTakeShortForm = (vaultId: string | null | undefined): boolean => {
		const vault = vaultId ? vaultById.get(vaultId) : undefined;
		return (
			!vault ||
			(!vault.shortForm && (vault.role === "owner" || vault.role === "admin"))
		);
	};
	const suggestionsOf = ({ suggestions, targets }: Found) =>
		suggestions.filter(({ vault }) => canTakeShortForm(targets[vault.id]));

	const makeRun = (
		{ hash, found, targets, suggestions }: Found,
		begun?: BegunImport,
	) => {
		if (accountId === null) throw new Error("An import needs an Account.");
		return new ImportRun(
			runtime,
			accountId,
			found.vaults.map(({ id, name, items, shortForm }, index) => {
				const chosen = suggestions.find(({ vault }) => vault.id === id);
				const isTidied = begun
					? begun.parts[index]?.isTidied
					: chosen?.isOn && canTakeShortForm(targets[id]);
				return {
					name,
					vaultId: targets[id] ?? null,
					...(isTidied && shortForm && chosen
						? {
								shortForm: chosen.shortForm,
								items: withoutShortForm(items, shortForm),
							}
						: { items }),
				};
			}),
			(marks) =>
				rememberImport(accountId, { hash, total: found.itemCount, ...marks }),
			begun,
		);
	};

	const go = async () => {
		const signal = left.current?.signal;
		const current = run.current;
		if (!current || !signal || accountId === null) return;
		const { hash, found } = current.found;
		const show = (isHeld: boolean) => {
			if (!signal.aborted)
				setState({ at: "running", progress: current.run.progress, isHeld });
		};
		show(false);
		try {
			const report = await current.run.go(signal, () => show(false));
			if (report === null) return show(true);
			run.current = null;
			forgetImport(accountId, hash);
			setState({ at: "done", report, isShared: found.isShared });
		} catch (error) {
			if (!signal.aborted) throw error;
		}
	};
	const start = (tidies: boolean) => {
		if (state.at !== "found" && state.at !== "shortForms") return;
		const found = tidies ? state : { ...state, suggestions: [] };
		run.current = { run: makeRun(found), found };
		void go();
	};
	const change = (next: (found: Found) => Partial<Found>) =>
		setState((current) =>
			current.at === "found" || current.at === "shortForms"
				? { ...current, ...next(current) }
				: current,
		);

	return {
		state,
		suggestions:
			state.at === "found" || state.at === "shortForms"
				? suggestionsOf(state)
				: [],
		read,
		start,
		hold: () => run.current?.run.hold(),
		goOn: () => void go(),
		/** Forgets how far this file was, and shows again what is in it. */
		startOver: () => {
			const current = run.current;
			if (!current || accountId === null) return;
			run.current = null;
			forgetImport(accountId, current.found.hash);
			setState({ at: "found", ...current.found });
		},
		/** Nobody wants to go on with what was begun before. */
		forget: () => {
			if (accountId === null) return;
			for (const { hash } of begunImports(accountId))
				forgetImport(accountId, hash);
		},
		choose: (providerId: ImportProviderId) =>
			setState({ at: "file", providerId }),
		askShortForms: () =>
			setState((current) =>
				current.at === "found" ? { ...current, at: "shortForms" } : current,
			),
		setTarget: (sourceId: string, vaultId: string | null) =>
			change(({ targets }) => ({
				targets: { ...targets, [sourceId]: vaultId },
			})),
		setSuggestion: (
			sourceId: string,
			next: Partial<Pick<Suggestion, "shortForm" | "isOn">>,
		) =>
			change(({ suggestions }) => ({
				suggestions: suggestions.map((each) =>
					each.vault.id === sourceId ? { ...each, ...next } : each,
				),
			})),
		/** One step back, or to the beginning. */
		back: () =>
			setState((current) => {
				if (current.at === "shortForms") return { ...current, at: "found" };
				return current.at === "found"
					? { at: "file", providerId: current.providerId }
					: BEGIN;
			}),
		reset,
	};
}

export type Importing = ReturnType<typeof useImport>;

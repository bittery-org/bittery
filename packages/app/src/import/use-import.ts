import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { plain } from "@bittery/ui";
import { useCallback, useEffect, useRef, useState } from "react";
import { useItems } from "../items/items-provider";
import { waitFor } from "../runtime/runtime-import-progress";
import { ImportProviderError, type ImportProviderId } from "./formats";
import {
	type BegunImport,
	begunImports,
	type Chosen,
	followImports,
	forgetImport,
	importAlone,
	isAsChosen,
	isHandedOver,
	otherImportEnds,
	rememberImport,
	thereOf,
	withArrived,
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
	chosen: Readonly<Record<string, Chosen>>;
	suggestions: readonly Suggestion[];
}

/** What is not sent yet from a Vault of the file. */
export interface Rest {
	vault: FoundVault;
	count: number;
}

type ImportState =
	/** `isOverElsewhere`: another tab has ended the import that somebody wanted to go on with here. */
	| { at: "provider"; isOverElsewhere?: boolean }
	| {
			at: "file";
			providerId: ImportProviderId;
			isReading?: boolean;
			lockedFile?: File;
			error?: string;
	  }
	| ({ at: "found" } & Found)
	/** One question for all short forms. */
	| ({ at: "shortForms" } & Found)
	| ({
			at: "running";
			progress: ImportProgress;
			isHeld: boolean;
			/** It began before this page was open, and nobody has gone on yet. */
			isFromBefore?: boolean;
			/** They need another Vault before it can go on. */
			rests?: readonly Rest[];
	  } & Found)
	/** Another tab imports into this Account right now. */
	| { at: "elsewhere" }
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
		found: Found;
		/** Made anew whenever it goes on. */
		run?: ImportRun;
		/** This Device has a note about it, as long as it is not over. */
		isBegun: boolean;
	} | null>(null);
	const left = useRef<AbortController>(null);
	useEffect(() => {
		const controller = new AbortController();
		left.current = controller;
		return () => controller.abort();
	}, []);

	const reading = useRef(0);
	const reset = useCallback(() => {
		reading.current++;
		run.current = null;
		setState(BEGIN);
	}, []);
	const read = async (
		file: File,
		providerId: ImportProviderId,
		otherFiles: File[] = [],
		unlock?: { password: string; keyFile?: File },
	) => {
		if (accountId === null) return;
		const attempt = ++reading.current;
		setState({
			at: "file",
			providerId,
			isReading: true,
			lockedFile: unlock ? file : undefined,
		});
		const signal = left.current?.signal;
		try {
			const { hash, ...exported } = await readExport(
				file,
				providerId,
				runtime,
				accountId,
				otherFiles,
				unlock,
				signal,
			);
			if (signal?.aborted || attempt !== reading.current) return;
			for (const vault of exported.vaults) vault.name = nameOfVault(vault, m);
			const found: Found = {
				providerId,
				hash,
				found: exported,
				chosen: {},
				suggestions: exported.vaults.flatMap((vault) =>
					vault.shortForm
						? [{ vault, shortForm: vault.shortForm.shortForm, isOn: true }]
						: [],
				),
			};
			let begun = await begunNow(found, signal);
			if (signal?.aborted || attempt !== reading.current) return;
			// Everything of it has arrived meanwhile, so this is a new import of the same file.
			if (
				begun &&
				isHandedOver(begun) &&
				begun.parts.every(({ underWay }) => underWay.length === 0)
			) {
				forgetImport(accountId, hash);
				begun = undefined;
			}
			setState(goOnWith(found, begun) ?? { at: "found", ...found });
		} catch (error) {
			if (signal?.aborted || attempt !== reading.current) return;
			const needsPassword =
				error instanceof ImportProviderError &&
				error.code === "password-required";
			setState({
				at: "file",
				providerId,
				lockedFile: needsPassword || unlock ? file : undefined,
				error: needsPassword ? undefined : importErrorText(error, m),
			});
		}
	};
	const isShared = (vaultId: string | null) =>
		vaultById.get(vaultId ?? "")?.type === "team";
	/**
	 * Without a word about it, whoever has one Vault of their own with this name means that one. What other
	 * people see is never a guess.
	 */
	const targetsOf = ({ found, chosen }: Found): Targets =>
		Object.fromEntries(
			found.vaults.map(({ id, name }) => {
				const choice = chosen[id];
				if (choice && isAsChosen(choice, sortedVaults))
					return [id, choice.vaultId];
				const [own, another] = sortedVaults.filter(
					(vault) =>
						vault.writable &&
						vault.type !== "team" &&
						plain(vault.name) === plain(name),
				);
				return [id, own && !another ? own.id : null];
			}),
		);

	/**
	 * A Vault that is there already keeps its short form, and only who manages it can give it one. If it gets
	 * several Vaults of the file, their titles still have to say which one they are from.
	 */
	const canTakeShortForm = (targets: Targets, sourceId: string): boolean => {
		const vault = vaultById.get(targets[sourceId] ?? "");
		return (
			!vault ||
			(!vault.shortForm &&
				(vault.role === "owner" || vault.role === "admin") &&
				Object.values(targets).filter((id) => id === vault.id).length === 1)
		);
	};

	const makeRun = (asked: Found, begun?: BegunImport) => {
		if (accountId === null) throw new Error("An import needs an Account.");
		const { hash, found, suggestions } = asked;
		const targets = targetsOf(asked);
		return new ImportRun(
			runtime,
			accountId,
			found.vaults.map(({ id, name, items, shortForm, files }, index) => {
				const chosen = suggestions.find(({ vault }) => vault.id === id);
				const isTidied = begun
					? begun.parts[index]?.isTidied
					: chosen?.isOn && canTakeShortForm(targets, id);
				const vaultId = targets[id] ?? null;
				return {
					name,
					files,
					vaultId,
					isShared: isShared(vaultId),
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

	const begunOf = ({ hash, found }: Found) =>
		begunImports(accountId ?? "").find(
			(each) =>
				each.hash === hash &&
				each.total === found.itemCount &&
				each.parts.length === found.vaults.length,
		);
	const operationsNow = (accountId: string, signal: AbortSignal) =>
		waitFor(runtime.operations(accountId), signal, (now) => now.operations);
	/** The same, as Core knows it now. */
	const begunNow = async (
		found: Found,
		signal = new AbortController().signal,
	) => {
		const begun = begunOf(found);
		if (!begun || accountId === null) return undefined;
		const operations = await operationsNow(accountId, signal);
		return {
			...begun,
			parts: begun.parts.map((part) => withArrived(part, operations)),
		};
	};
	/** Shows how far this file is, if an import of it has begun. */
	const goOnWith = (
		found: Found,
		begun: BegunImport | undefined,
	): ImportState | null => {
		if (!begun) return null;
		const begunRun = makeRun(found, begun);
		run.current = { run: begunRun, found, isBegun: true };
		return {
			at: "running",
			...found,
			progress: begunRun.progress,
			isHeld: true,
			isFromBefore: true,
		};
	};

	/** The rest of these Vaults of the file goes where somebody has just said. */
	const withAnswers = (
		begun: BegunImport,
		{ vaults }: FoundExport,
		answers: Targets,
	): BegunImport => {
		const before = vaults.map(({ id }, index) => [
			id,
			begun.parts[index]?.vaultId ?? null,
		]);
		const targets: Targets = { ...Object.fromEntries(before), ...answers };
		const parts = begun.parts.map((part, index) => {
			const { id = "" } = vaults[index] ?? {};
			const vaultId = answers[id];
			// What was on its way when a page closed is first looked for in the Vault that it was for.
			if (vaultId === undefined || begun.sent) return part;
			const { vaultId: earlier, earlierVaultIds } = part;
			return {
				...part,
				vaultId,
				isShared: isShared(vaultId),
				earlierVaultIds:
					earlier && thereOf(part) > 0
						? [...earlierVaultIds, earlier]
						: earlierVaultIds,
				isTidied: part.isTidied && canTakeShortForm(targets, id),
				isReady: false,
			};
		});
		return { ...begun, parts };
	};

	const go = async (answers: Targets) => {
		const { signal } = left.current ?? {};
		const current = run.current;
		if (!current || !signal || accountId === null) return;
		try {
			const work = () => goAlone(current, answers, signal);
			if (await importAlone(accountId, work)) return;
			if (signal.aborted) return;
			setState({ at: "elsewhere" });
			let isSame = false;
			const look = () => {
				isSame ||= begunOf(current.found) !== undefined;
			};
			look();
			const stop = followImports(look);
			await otherImportEnds(accountId, signal).finally(stop);
			if (run.current !== current) return;
			const next: ImportState =
				goOnWith(current.found, await begunNow(current.found, signal)) ??
				(isSame
					? { at: "provider", isOverElsewhere: true }
					: { at: "found", ...current.found });
			// Somebody may have closed the card meanwhile.
			setState((now) => (now.at === "elsewhere" ? next : now));
		} catch (error) {
			if (!signal.aborted) throw error;
		}
	};
	/** Another tab may have gone on with the same file since, so what is stored counts. */
	const goAlone = async (
		current: NonNullable<typeof run.current>,
		answers: Targets,
		signal: AbortSignal,
	) => {
		if (accountId === null) return;
		const { hash, found } = current.found;
		const begun = begunOf(current.found);
		if (current.isBegun && !begun) {
			run.current = null;
			return setState({ at: "provider", isOverElsewhere: true });
		}
		const running = makeRun(
			current.found,
			begun && withAnswers(begun, found, answers),
		);
		current.run = running;
		current.isBegun = true;
		const show = (isHeld: boolean) => {
			if (signal.aborted) return;
			setState({
				at: "running",
				...current.found,
				progress: running.progress,
				isHeld,
				rests: running.homeless.flatMap(({ index, count }) => {
					const vault = found.vaults[index];
					return vault ? [{ vault, count }] : [];
				}),
			});
		};
		show(false);
		const report = await running.go(signal, () => show(false));
		if (report === null) return show(true);
		run.current = null;
		forgetImport(accountId, hash);
		setState({ at: "done", report, isShared: found.isShared });
	};
	const start = (tidies: boolean) => {
		if (state.at !== "found" && state.at !== "shortForms") return;
		const { at: _, ...found } = state;
		run.current = {
			found: tidies ? found : { ...found, suggestions: [] },
			isBegun: false,
		};
		void go({});
	};
	const change = (next: (found: Found) => Partial<Found>) =>
		setState((current) =>
			"chosen" in current ? { ...current, ...next(current) } : current,
		);

	const targets = "chosen" in state ? targetsOf(state) : {};
	return {
		state,
		targets,
		suggestions:
			state.at === "found" || state.at === "shortForms"
				? state.suggestions.filter(({ vault }) =>
						canTakeShortForm(targets, vault.id),
					)
				: [],
		read,
		start,
		hold: () => run.current?.run?.hold(),
		goOn: () => {
			const { rests = [] } = state.at === "running" ? state : {};
			void go(
				Object.fromEntries(
					rests.map(({ vault }) => [vault.id, targets[vault.id] ?? null]),
				),
			);
		},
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
			change(({ chosen }) => ({
				chosen: {
					...chosen,
					[sourceId]: { vaultId, isShared: isShared(vaultId) },
				},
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
				if (current.at === "file" && current.lockedFile)
					return { at: "file", providerId: current.providerId };
				if (current.at === "shortForms") return { ...current, at: "found" };
				return current.at === "found"
					? { at: "file", providerId: current.providerId }
					: BEGIN;
			}),
		reset,
	};
}

export type Importing = ReturnType<typeof useImport>;

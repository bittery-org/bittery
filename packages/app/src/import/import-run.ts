import {
	type ImportItemDraft,
	type RuntimeClient,
	RuntimeRequestError,
} from "@bittery/client-runtime/client";
import type { RuntimeErrorCode } from "@bittery/client-runtime/protocol";
import {
	waitForOperations,
	waitForRuntimeOperation,
} from "../runtime/runtime-import-progress";
import type { PartMark, SentItems } from "./import-memory";

/** So many Items go to Core at once. */
const BATCH = 200;

/** What comes from one Vault of the file, and where it goes. */
interface ImportPart {
	name: string;
	/** `null` makes a new Vault with this name. */
	vaultId: string | null;
	/** The Vault gets it, and `items` have titles without it. */
	shortForm?: string;
	items: readonly ImportItemDraft[];
}

export interface ImportProgress {
	/** The Vault that is being filled. */
	name: string;
	/** Items that are saved or cannot be saved. */
	done: number;
	total: number;
}

export interface ImportReport {
	importedCount: number;
	/** How many Vaults have something from the file. */
	vaultCount: number;
	/** How many Vaults got a short form. */
	shortFormCount: number;
	/** What did not come along, for each Vault of the file. */
	failures: { name: string; count: number }[];
}

/** How far an import is, for whoever goes on with it. */
export interface ImportMarks {
	parts: readonly PartMark[];
	sent?: SentItems;
}

type Runtime = Pick<
	RuntimeClient,
	"createVault" | "updateVault" | "importItems" | "operations"
>;

type RunningPart = ImportPart & PartMark;

/** These say nothing about a Vault or its Items. The import stops where it is and can go on later. */
const STOPS_ALL: readonly RuntimeErrorCode[] = [
	"RUNTIME_CLOSED",
	"CANCELLED",
	"ACCOUNT_MISSING",
	"AUTHENTICATION_REQUIRED",
	"STORAGE_UNAVAILABLE",
];
const isCode = (error: unknown, codes: readonly RuntimeErrorCode[]) =>
	error instanceof RuntimeRequestError && codes.includes(error.code);

/**
 * Saves an import Vault by Vault. It can stop between two batches and go on behind the last one that
 * Core has accepted, so nothing comes twice.
 */
export class ImportRun {
	private readonly parts: RunningPart[];
	private sent: SentItems | undefined;
	/** Core was here when it accepted the last new Vault. */
	private madeAt = 0n;
	private isHeld = false;

	constructor(
		private readonly runtime: Runtime,
		private readonly accountId: string,
		parts: readonly ImportPart[],
		/** Called before and after Core gets something. */
		private readonly onMarks: (marks: ImportMarks) => void = () => {},
		/** Where an import of the same parts has stopped. */
		begun?: ImportMarks,
	) {
		this.sent = begun?.sent;
		this.parts = parts.map((part, index) => ({
			next: 0,
			missing: 0,
			isReady: false,
			isTidied: part.shortForm !== undefined,
			...part,
			...begun?.parts[index],
		}));
	}

	get progress(): ImportProgress {
		const current =
			this.parts.find(({ next, items }) => next < items.length) ??
			this.parts.at(-1);
		return {
			name: current?.name ?? "",
			done: this.parts.reduce((sum, { next }) => sum + next, 0),
			total: this.parts.reduce((sum, { items }) => sum + items.length, 0),
		};
	}

	/** The batch that is under way still ends. */
	hold() {
		this.isHeld = true;
	}

	/**
	 * Answers with the report, or with nothing if it was held or cannot go on right now. Leaving through
	 * `signal` rejects.
	 */
	async go(
		signal: AbortSignal,
		onProgress: () => void,
	): Promise<ImportReport | null> {
		this.isHeld = false;
		try {
			// From here on another tab with the same file knows about it.
			this.remember();
			await this.findSent(signal);
			// All Vaults first, so that nobody has to say again after a break what they chose for them.
			for (const step of [this.prepare, this.fill])
				for (const part of this.parts) {
					if (part.next >= part.items.length) continue;
					if (this.isHeld) return null;
					onProgress();
					await this.orGiveUp(part, signal, () =>
						step.call(this, part, signal, onProgress),
					);
				}
		} catch (error) {
			if (signal.aborted || !isCode(error, STOPS_ALL)) throw error;
			return null;
		}
		if (this.isHeld && this.progress.done < this.progress.total) return null;
		onProgress();
		return this.report;
	}

	private get report(): ImportReport {
		const counts = this.parts.map(({ name, items, missing, isTidied }) => ({
			name,
			count: missing,
			isTidied,
			imported: items.length - missing,
		}));
		const filled = counts.filter(({ imported }) => imported > 0);
		return {
			importedCount: filled.reduce((sum, { imported }) => sum + imported, 0),
			vaultCount: filled.length,
			shortFormCount: filled.filter(({ isTidied }) => isTidied).length,
			failures: counts
				.filter(({ count }) => count > 0)
				.map(({ name, count }) => ({ name, count })),
		};
	}

	private remember() {
		this.onMarks({
			parts: this.parts.map(
				({ vaultId, next, missing, isTidied, isReady }) => ({
					vaultId,
					next,
					missing,
					isTidied,
					isReady,
				}),
			),
			sent: this.sent,
		});
	}

	/** What goes wrong with one Vault does not have to concern the others. */
	private async orGiveUp(
		part: RunningPart,
		signal: AbortSignal,
		step: () => Promise<void>,
	) {
		try {
			await step();
		} catch (error) {
			if (signal.aborted || isCode(error, STOPS_ALL)) throw error;
			part.missing += part.items.length - part.next;
			part.next = part.items.length;
			this.sent = undefined;
			this.remember();
		}
	}

	/** The page may have closed before Core could say that it has a batch. */
	private async findSent(signal: AbortSignal) {
		const { sent } = this;
		const part = sent && this.parts[sent.part];
		if (!part) return;
		const importIds = await this.importIds(signal);
		if (importIds.some((id) => !sent.knownIds.includes(id)))
			part.next += sent.count;
		this.sent = undefined;
		this.remember();
	}

	private importIds(signal: AbortSignal): Promise<string[]> {
		return waitForOperations(
			this.runtime,
			this.accountId,
			signal,
			({ operations }) =>
				operations
					.filter(({ kind }) => kind === "importItems")
					.map(({ operationId }) => operationId),
		);
	}

	/** Gives the Vault and its short form to Core. */
	private async prepare(part: RunningPart, signal: AbortSignal) {
		if (part.isReady) return;
		signal.throwIfAborted();
		const { accountId } = this;
		const { name, vaultId, shortForm } = part;
		if (vaultId === null) {
			const made = await this.runtime.createVault({
				accountId,
				name,
				icon: "folder",
				vaultType: "personal",
				shortForm: shortForm ?? null,
			});
			part.vaultId = made.vaultId;
			this.madeAt = BigInt(made.replicaRevision);
		} else if (shortForm)
			await this.runtime.updateVault({
				accountId,
				vaultId,
				name: null,
				icon: { type: "unchanged" },
				shortForm: { type: "set", value: shortForm },
			});
		part.isReady = true;
		this.remember();
	}

	/** Brings the Items of a Vault, one batch after the other. */
	private async fill(
		part: RunningPart,
		signal: AbortSignal,
		onProgress: () => void,
	) {
		const vaultId = part.vaultId ?? "";
		await this.vaultsArrive(signal);
		let size = BATCH;
		while (part.next < part.items.length && !this.isHeld) {
			onProgress();
			const items = part.items.slice(part.next, part.next + size);
			this.sent = {
				part: this.parts.indexOf(part),
				count: items.length,
				knownIds: await this.importIds(signal),
			};
			this.remember();
			signal.throwIfAborted();
			let operationId: string | null = null;
			try {
				const accepted = await this.runtime.importItems({
					accountId: this.accountId,
					vaultId,
					items,
				});
				operationId = accepted.operationId;
			} catch (error) {
				if (!isCode(error, ["SIZE_REJECTED"])) throw error;
				// Only Core knows how large a batch gets. An Item that is too large alone stays behind.
				if (items.length > 1) {
					size = Math.floor(items.length / 2);
					continue;
				}
				part.missing += 1;
			}
			// Before the answer of the Server, because Core sends what it has accepted, whatever happens here.
			part.next += items.length;
			this.sent = undefined;
			this.remember();
			if (operationId)
				await this.arrive(part, items.length, operationId, signal);
			size = BATCH;
		}
	}

	/** The Server says how many of them it has. */
	private async arrive(
		part: RunningPart,
		count: number,
		operationId: string,
		signal: AbortSignal,
	) {
		let importedCount = 0;
		try {
			const operation = await waitForRuntimeOperation(
				this.runtime,
				this.accountId,
				operationId,
				signal,
			);
			importedCount = operation.importedCount ?? 0;
		} catch (error) {
			// Core still sends them.
			if (signal.aborted || isCode(error, STOPS_ALL)) importedCount = count;
			throw error;
		} finally {
			part.missing += count - importedCount;
			this.remember();
		}
	}

	/** Core puts Items only into a Vault that the Server knows. */
	private vaultsArrive(signal: AbortSignal) {
		return waitForOperations(
			this.runtime,
			this.accountId,
			signal,
			({ operations, replicaRevision }) =>
				BigInt(replicaRevision) < this.madeAt ||
				operations.some(
					({ kind, resolution }) =>
						kind === "createVault" && resolution === "pending",
				)
					? undefined
					: true,
		);
	}
}

import {
	type ImportItemDraft,
	type RuntimeClient,
	RuntimeRequestError,
} from "@bittery/client-runtime/client";
import type {
	OperationProjection,
	RuntimeErrorCode,
} from "@bittery/client-runtime/protocol";
import { waitForOperations } from "../runtime/runtime-import-progress";
import {
	arrivedOf,
	type Batch,
	isKnown,
	type PartMark,
	type SentItems,
} from "./import-memory";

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
	/** Items that the Server has, or that cannot be saved. */
	done: number;
	total: number;
	/** Core has all of them, so there is nothing left to hold, and nothing is lost with the page. */
	isHandedOver: boolean;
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
 * Saves an import Vault by Vault. Core gets all batches of a Vault at once, because it reads the whole
 * Account again when the last one has arrived. It can stop between two batches and go on behind the last
 * one that Core has accepted, so nothing comes twice.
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
			underWay: [],
			missing: 0,
			isReady: false,
			isTidied: part.shortForm !== undefined,
			...part,
			...begun?.parts[index],
		}));
	}

	get progress(): ImportProgress {
		const current =
			this.parts.find((part) => arrivedOf(part) < part.items.length) ??
			this.parts.at(-1);
		return {
			name: current?.name ?? "",
			done: this.parts.reduce((sum, part) => sum + arrivedOf(part), 0),
			total: this.parts.reduce((sum, { items }) => sum + items.length, 0),
			isHandedOver: this.parts.every(({ next, items }) => next >= items.length),
		};
	}

	/** What Core has already still arrives. */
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
					if (arrivedOf(part) >= part.items.length) continue;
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
				({ vaultId, next, underWay, missing, isTidied, isReady }) => ({
					vaultId,
					next,
					underWay,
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
		const operationId = importIds.find((id) => !sent.knownIds.includes(id));
		if (operationId !== undefined) this.handOver(part, sent.count, operationId);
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

	/** Brings the Items of a Vault, and answers once the Server has said something about each batch. */
	private async fill(
		part: RunningPart,
		signal: AbortSignal,
		onProgress: () => void,
	) {
		// The ones from before the break are under way already.
		const arrivals: Promise<void>[] = [];
		const follow = (batch: Batch, acceptedAt: bigint) => {
			const arrival = this.arrive(part, batch, acceptedAt, signal, onProgress);
			// Somebody asks for the answer below, once all batches are handed over.
			arrival.catch(() => {});
			arrivals.push(arrival);
		};
		for (const batch of part.underWay) follow(batch, 0n);
		try {
			await this.vaultsArrive(signal);
			let size = BATCH;
			while (part.next < part.items.length && !this.isHeld) {
				const items = part.items.slice(part.next, part.next + size);
				const importIds = await this.importIds(signal);
				this.sent = {
					part: this.parts.indexOf(part),
					count: items.length,
					// Core may show the last ones only a moment later.
					knownIds: [
						...importIds,
						...part.underWay.map(({ operationId }) => operationId),
					],
				};
				this.remember();
				signal.throwIfAborted();
				try {
					const { operationId, replicaRevision } =
						await this.runtime.importItems({
							accountId: this.accountId,
							vaultId: part.vaultId ?? "",
							items,
						});
					// Before the answer of the Server, because Core sends what it has accepted, whatever happens here.
					const batch = this.handOver(part, items.length, operationId);
					follow(batch, BigInt(replicaRevision));
				} catch (error) {
					if (!isCode(error, ["SIZE_REJECTED"])) throw error;
					// Only Core knows how large a batch gets. An Item that is too large alone stays behind.
					if (items.length > 1) {
						size = Math.floor(items.length / 2);
						continue;
					}
					part.missing += 1;
					part.next += 1;
				}
				this.sent = undefined;
				this.remember();
				onProgress();
				size = BATCH;
			}
		} finally {
			// Each of them counts for itself, also if another one or the next batch goes wrong.
			await Promise.allSettled(arrivals);
		}
		await Promise.all(arrivals);
	}

	private handOver(
		part: RunningPart,
		count: number,
		operationId: string,
	): Batch {
		const batch = { operationId, count };
		part.next += count;
		part.underWay = [...part.underWay, batch];
		return batch;
	}

	/**
	 * Counts the batch once the Server has it or refuses it, and answers when its Items are here. In between
	 * Core reads the Account again, once for all batches.
	 */
	private async arrive(
		part: RunningPart,
		batch: Batch,
		acceptedAt: bigint,
		signal: AbortSignal,
		onProgress: () => void,
	) {
		const { operationId, count } = batch;
		const waitUntil = (isEnough: (it: OperationProjection) => boolean) =>
			waitForOperations(
				this.runtime,
				this.accountId,
				signal,
				({ operations, replicaRevision }) => {
					const found = operations.find((it) => it.operationId === operationId);
					// Core keeps what was refused, and of the others only the last hundred.
					if (!found)
						return BigInt(replicaRevision) < acceptedAt ? undefined : count;
					if (!isEnough(found)) return undefined;
					return found.resolution === "rejected"
						? 0
						: (found.importedCount ?? count);
				},
			);
		const imported = await waitUntil(isKnown);
		part.missing += count - imported;
		part.underWay = part.underWay.filter((each) => each !== batch);
		this.remember();
		onProgress();
		await waitUntil(({ resolution }) => resolution !== "pending");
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

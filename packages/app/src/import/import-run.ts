import {
	type ImportItemDraft,
	type RuntimeClient,
	RuntimeRequestError,
} from "@bittery/client-runtime/client";
import { mapRuntimeVaults } from "@bittery/client-runtime/presentation";
import type {
	ItemProjection,
	OperationProjection,
	OperationsProjection,
	RuntimeErrorCode,
} from "@bittery/client-runtime/protocol";
import { waitFor } from "../runtime/runtime-import-progress";
import {
	arrivedOf,
	type Batch,
	type Chosen,
	isAsChosen,
	isKnown,
	type PartMark,
	type SentItems,
	thereOf,
	withArrived,
} from "./import-memory";

/** So many Items go to Core at once. */
const BATCH = 200;

/** What comes from one Vault of the file, and where it goes. */
interface ImportPart extends Chosen {
	/** Also of the Vault, if it gets a new one. */
	name: string;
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
	/** The same for what may have come along or not. */
	unclear: { name: string; count: number }[];
}

/** How far an import is, for whoever goes on with it. */
export interface ImportMarks {
	parts: readonly PartMark[];
	sent?: SentItems;
}

type Runtime = Pick<
	RuntimeClient,
	"createVault" | "updateVault" | "importItems" | "operations" | "items"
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
/** Only after these it is open whether Core has what it got. Everything else is a clear no. */
const LEAVES_OPEN: readonly RuntimeErrorCode[] = [
	"RUNTIME_CLOSED",
	"CANCELLED",
];
const isCode = (error: unknown, codes: readonly RuntimeErrorCode[]) =>
	error instanceof RuntimeRequestError && codes.includes(error.code);

/** What tells an Item apart. Core shows it without its secret keys. */
const looksOf = ({ data }: ImportItemDraft["draft"] | ItemProjection["data"]) =>
	JSON.stringify(
		["title", "url", "username", "password", "cardNumber", "note", "notes"].map(
			(name) => (data as unknown as Record<string, unknown>)[name] ?? "",
		),
	);

/**
 * Saves an import Vault by Vault. Core gets all batches of a Vault at once, because it reads the whole
 * Account again when the last one has arrived. It can stop between two batches and go on behind the last
 * one that Core has accepted, so nothing comes twice.
 */
export class ImportRun {
	private readonly parts: RunningPart[];
	private sent: SentItems | undefined;
	/** Core was here when it accepted something from this import last. */
	private acceptedAt = 0n;
	/** Of these parts so many Items need another Vault before the import can go on. */
	homeless: readonly { index: number; count: number }[] = [];
	/** Ends when somebody holds the import or leaves the page. Then nobody waits for the Server any more. */
	private waiting = new AbortController();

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
			unclear: 0,
			isReady: false,
			isTidied: part.shortForm !== undefined,
			earlierVaultIds: [],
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

	/** Stops at once. What Core has already still arrives, and whoever goes on asks for it then. */
	hold() {
		this.waiting.abort();
	}

	/**
	 * Answers with the report, or with nothing if it was held or cannot go on right now. Leaving through
	 * `left` rejects.
	 */
	async go(
		left: AbortSignal,
		onProgress: () => void,
	): Promise<ImportReport | null> {
		left.throwIfAborted();
		const waiting = new AbortController();
		this.waiting = waiting;
		const { signal } = waiting;
		left.addEventListener("abort", () => waiting.abort(), { once: true });
		try {
			// From here on another tab with the same file knows about it.
			this.remember();
			await this.findSent(signal);
			await this.checkTargets(signal);
			// All Vaults first, so that nobody has to say again after a break what they chose for them.
			for (const step of [this.prepare, this.fill])
				for (const part of this.parts) {
					if (arrivedOf(part) >= part.items.length) continue;
					signal.throwIfAborted();
					onProgress();
					await this.orGiveUp(part, signal, () =>
						step.call(this, part, signal, onProgress),
					);
				}
		} catch (error) {
			if (left.aborted || !(signal.aborted || isCode(error, STOPS_ALL)))
				throw error;
			if (signal.aborted) await this.countArrived(left);
			return null;
		}
		onProgress();
		return this.report;
	}

	private get report(): ImportReport {
		const filled = this.parts.filter((part) => thereOf(part) > 0);
		const vaultsOf = (parts: readonly RunningPart[]) =>
			new Set(
				parts.flatMap(({ vaultId, earlierVaultIds }) => [
					vaultId,
					...earlierVaultIds,
				]),
			).size;
		const countsOf = (what: "missing" | "unclear") =>
			this.parts
				.filter((part) => part[what] > 0)
				.map((part) => ({ name: part.name, count: part[what] }));
		return {
			importedCount: filled.reduce((sum, part) => sum + thereOf(part), 0),
			vaultCount: vaultsOf(filled),
			shortFormCount: vaultsOf(filled.filter(({ isTidied }) => isTidied)),
			failures: countsOf("missing"),
			unclear: countsOf("unclear"),
		};
	}

	private remember() {
		this.onMarks({
			parts: this.parts.map((part) => ({
				vaultId: part.vaultId,
				isShared: part.isShared,
				earlierVaultIds: part.earlierVaultIds,
				next: part.next,
				underWay: part.underWay,
				missing: part.missing,
				unclear: part.unclear,
				isTidied: part.isTidied,
				isReady: part.isReady,
			})),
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
			await this.checkTargets(signal, part);
			part.missing += part.items.length - part.next;
			part.next = part.items.length;
			this.remember();
		}
	}

	/** Looks at the Operations, not before everything is among them that Core has accepted here. */
	private look<Answer>(
		signal: AbortSignal,
		find: (now: OperationsProjection) => Answer | undefined,
	) {
		return waitFor(this.runtime.operations(this.accountId), signal, (now) =>
			BigInt(now.replicaRevision) < this.acceptedAt ? undefined : find(now),
		);
	}

	/** What has arrived so far counts. Core brings the rest, and whoever goes on asks for it then. */
	private async countArrived(left: AbortSignal) {
		const operations = await this.look(left, (now) => now.operations).catch(
			() => null,
		);
		if (!operations) return;
		for (const part of this.parts)
			part.underWay = withArrived(part, operations).underWay;
		this.remember();
	}

	/**
	 * The page has closed before Core could say whether it has a batch, and its imports do not tell it any
	 * more. Core takes a batch as a whole, so the Items in the Vault do. If only some of them are there,
	 * somebody has changed the others since, or it never came. Then nothing is sent again.
	 */
	private async findSent(signal: AbortSignal) {
		const { sent } = this;
		const part = sent && this.parts[sent.part];
		if (!part) return;
		const items = part.items.slice(part.next, part.next + sent.count);
		const come = (await this.countAlike(part, items, signal)) - sent.alike;
		if (come > 0) part.next += sent.count;
		if (come > 0 && come < sent.count) part.unclear += sent.count;
		this.sent = undefined;
		this.remember();
	}

	/** How many Items in the Vault look like one of these. */
	private countAlike(
		{ vaultId }: RunningPart,
		items: readonly ImportItemDraft[],
		signal: AbortSignal,
	): Promise<number> {
		const looks = new Set(items.map(({ draft }) => looksOf(draft)));
		return waitFor(
			this.runtime.items(this.accountId),
			signal,
			(shown) =>
				shown.items.filter(
					(item) => item.vaultId === vaultId && looks.has(looksOf(item.data)),
				).length,
		);
	}

	/** Stops the import before something goes to a Vault that is not what somebody chose any more. */
	private async checkTargets(signal: AbortSignal, refused?: RunningPart) {
		const vaults = await waitFor(
			this.runtime.items(this.accountId),
			signal,
			mapRuntimeVaults,
		);
		this.homeless = this.parts.flatMap((part, index) => {
			const count = part.items.length - part.next;
			if (count === 0 || isAsChosen(part, vaults)) return [];
			// Core shows a new Vault only a moment after it has it. One that is gone takes nothing.
			const isShown = vaults.some(({ id }) => id === part.vaultId);
			return isShown || part === refused ? [{ index, count }] : [];
		});
		if (this.homeless.length > 0) this.hold();
		signal.throwIfAborted();
	}

	/** Gives the Vault and its short form to Core. */
	private async prepare(part: RunningPart) {
		if (part.isReady) return;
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
			this.acceptedAt = BigInt(made.replicaRevision);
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
		const follow = (batch: Batch) => {
			const arrival = this.arrive(part, batch, signal, onProgress);
			// Somebody asks for the answer below, once all batches are handed over.
			arrival.catch(() => {});
			arrivals.push(arrival);
		};
		for (const batch of part.underWay) follow(batch);
		try {
			await this.vaultsArrive(signal);
			let size = BATCH;
			while (part.next < part.items.length) {
				const items = part.items.slice(part.next, part.next + size);
				const knownIds = await this.look(signal, ({ operations }) =>
					operations
						.filter(({ kind }) => kind === "importItems")
						.map(({ operationId }) => operationId),
				);
				const alike = await this.countAlike(part, items, signal);
				await this.checkTargets(signal);
				this.sent = {
					part: this.parts.indexOf(part),
					count: items.length,
					knownIds,
					alike,
				};
				this.remember();
				let refusal: unknown;
				try {
					const { operationId, replicaRevision } =
						await this.runtime.importItems({
							accountId: this.accountId,
							vaultId: part.vaultId ?? "",
							items,
						});
					this.acceptedAt = BigInt(replicaRevision);
					// Before the answer of the Server, because Core sends what it has accepted, whatever happens here.
					const batch = { operationId, count: items.length };
					part.next += batch.count;
					part.underWay = [...part.underWay, batch];
					follow(batch);
				} catch (error) {
					if (isCode(error, LEAVES_OPEN)) throw error;
					refusal = error;
				}
				// Only Core knows how large a batch gets. An Item that is too large alone stays behind.
				const isTooLarge = isCode(refusal, ["SIZE_REJECTED"]);
				if (isTooLarge && items.length === 1) {
					part.missing += 1;
					part.next += 1;
				}
				this.sent = undefined;
				this.remember();
				if (refusal && !isTooLarge) throw refusal;
				onProgress();
				size = isTooLarge ? Math.ceil(items.length / 2) : BATCH;
			}
		} finally {
			// Each of them counts for itself, also if another one or the next batch goes wrong.
			await Promise.allSettled(arrivals);
		}
		await Promise.all(arrivals);
	}

	/**
	 * Counts the batch once the Server has it or refuses it, and answers when its Items are here. In between
	 * Core reads the Account again, once for all batches.
	 */
	private async arrive(
		part: RunningPart,
		batch: Batch,
		signal: AbortSignal,
		onProgress: () => void,
	) {
		const { operationId, count } = batch;
		const waitUntil = (isEnough: (it: OperationProjection) => boolean) =>
			this.look(signal, ({ operations }) => {
				const found = operations.find((it) => it.operationId === operationId);
				// Core keeps what was refused, and of the others only the last hundred.
				if (!found) return count;
				if (!isEnough(found)) return undefined;
				return found.resolution === "rejected"
					? 0
					: (found.importedCount ?? count);
			});
		const imported = await waitUntil(isKnown);
		part.missing += count - imported;
		part.underWay = part.underWay.filter((each) => each !== batch);
		this.remember();
		onProgress();
		await waitUntil(({ resolution }) => resolution !== "pending");
	}

	/** Core puts Items only into a Vault that the Server knows. */
	private vaultsArrive(signal: AbortSignal) {
		return this.look(signal, ({ operations }) =>
			operations.some(
				({ kind, resolution }) =>
					kind === "createVault" && resolution === "pending",
			)
				? undefined
				: true,
		);
	}
}

import {
	type ImportItemDraft,
	type RuntimeClient,
	RuntimeRequestError,
} from "@bittery/client-runtime/client";
import { waitForRuntimeOperation } from "../runtime/runtime-import-progress";

/** So many Items go to Core at once. */
const BATCH = 200;

/** What comes from one Vault of the file, and where it goes. */
export interface ImportPart {
	name: string;
	/** `null` makes a new Vault with this name. */
	vaultId: string | null;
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
	/** What did not come along, for each Vault of the file. */
	failures: { name: string; count: number }[];
}

type Runtime = Pick<
	RuntimeClient,
	"createVault" | "importItems" | "operations"
>;

/**
 * Saves an import Vault by Vault. It can stop between two batches and go on behind the last one that
 * Core has accepted, so nothing comes twice.
 */
export class ImportRun {
	private readonly parts: {
		name: string;
		vaultId: string | null;
		items: readonly ImportItemDraft[];
		next: number;
		imported: number;
		isOver: boolean;
	}[];
	private isHeld = false;

	constructor(
		private readonly runtime: Runtime,
		private readonly accountId: string,
		parts: readonly ImportPart[],
	) {
		this.parts = parts.map((part) => ({
			...part,
			next: 0,
			imported: 0,
			isOver: false,
		}));
	}

	get progress(): ImportProgress {
		const current =
			this.parts.find(({ isOver }) => !isOver) ?? this.parts.at(-1);
		const sum = (count: (part: (typeof this.parts)[number]) => number) =>
			this.parts.reduce((total, part) => total + count(part), 0);
		return {
			name: current?.name ?? "",
			done: sum((part) => (part.isOver ? part.items.length : part.imported)),
			total: sum((part) => part.items.length),
		};
	}

	/** The batch that is under way still ends. */
	hold() {
		this.isHeld = true;
	}

	/** Answers with the report, or with nothing if it was held. Leaving through `signal` rejects. */
	async go(
		signal: AbortSignal,
		onProgress: () => void,
	): Promise<ImportReport | null> {
		this.isHeld = false;
		for (const part of this.parts) {
			while (!part.isOver) {
				if (this.isHeld) return null;
				onProgress();
				try {
					part.vaultId ??= await this.makeVault(part.name, signal);
					const items = part.items.slice(part.next, part.next + BATCH);
					// Before the answer, because Core keeps what it has accepted.
					part.next += items.length;
					part.imported += await this.save(part.vaultId, items, signal);
					part.isOver = part.next >= part.items.length;
				} catch (error) {
					if (signal.aborted) throw error;
					// The other Vaults do not have to suffer from it.
					part.isOver = true;
				}
			}
		}
		onProgress();
		return {
			importedCount: this.parts.reduce((sum, part) => sum + part.imported, 0),
			vaultCount: this.parts.filter(({ imported }) => imported > 0).length,
			failures: this.parts
				.map(({ name, items, imported }) => ({
					name,
					count: items.length - imported,
				}))
				.filter(({ count }) => count > 0),
		};
	}

	private async makeVault(name: string, signal: AbortSignal): Promise<string> {
		const { vaultId, operationId } = await this.runtime.createVault({
			accountId: this.accountId,
			name,
			icon: "folder",
			vaultType: "personal",
		});
		await this.settle(operationId, signal);
		return vaultId;
	}

	/** Answers how many of them the Server has. */
	private async save(
		vaultId: string,
		items: readonly ImportItemDraft[],
		signal: AbortSignal,
	): Promise<number> {
		signal.throwIfAborted();
		try {
			const { operationId } = await this.runtime.importItems({
				accountId: this.accountId,
				vaultId,
				items: [...items],
			});
			const { importedCount } = await this.settle(operationId, signal);
			return importedCount ?? 0;
		} catch (error) {
			if (
				!(error instanceof RuntimeRequestError) ||
				error.code !== "SIZE_REJECTED"
			)
				throw error;
			// Only Core knows how large a batch gets. An Item that is too large alone stays behind.
			if (items.length === 1) return 0;
			const middle = Math.floor(items.length / 2);
			return (
				(await this.save(vaultId, items.slice(0, middle), signal)) +
				(await this.save(vaultId, items.slice(middle), signal))
			);
		}
	}

	private settle(operationId: string, signal: AbortSignal) {
		return waitForRuntimeOperation(
			this.runtime,
			this.accountId,
			operationId,
			signal,
		);
	}
}

import type { RuntimeVaultOption } from "@bittery/client-runtime/presentation";
import type { OperationProjection } from "@bittery/client-runtime/protocol";
import { AccountNotes, useAccountNotes } from "../start/account-notes";

/** Where somebody lets Items go. */
export interface Chosen {
	/** `null` is a new Vault. */
	vaultId: string | null;
	/** Other people saw it then. */
	isShared: boolean;
}

/** It holds as long as Items can be saved there and nobody else sees them who did not then. */
export const isAsChosen = (
	{ vaultId, isShared }: Chosen,
	vaults: readonly RuntimeVaultOption[],
): boolean =>
	vaultId === null ||
	vaults.some(
		({ id, writable, type }) =>
			id === vaultId && writable && (isShared || type !== "team"),
	);

/** Items that Core has accepted together. */
export interface Batch {
	operationId: string;
	count: number;
}

/** So many Items of a Vault are at the Server, or cannot be saved. */
export const arrivedOf = ({
	next,
	underWay,
}: Pick<PartMark, "next" | "underWay">): number =>
	underWay.reduce((sum, { count }) => sum - count, next);

/** So many Items of a Vault did come along, for certain. */
export const thereOf = (part: PartMark): number =>
	arrivedOf(part) - part.missing - part.unclear;

/** Whether the Server has said how much of a batch it has, or that it has nothing. */
export const isKnown = ({
	resolution,
	importedCount,
}: OperationProjection): boolean =>
	resolution !== "pending" || importedCount !== null;

/** Core goes on without the page, so what it says now counts more than what was noted then. */
export const withArrived = <Part extends Pick<PartMark, "underWay">>(
	part: Part,
	operations: readonly OperationProjection[],
): Part => ({
	...part,
	// Of what has arrived Core keeps only the last answers. What waits or was refused is always there.
	underWay: part.underWay.filter(({ operationId }) =>
		operations.some(
			(it) =>
				it.operationId === operationId &&
				(!isKnown(it) || it.resolution === "rejected"),
		),
	),
});

/**
 * What became of the Items that were on their way when a page closed, as far as the imports of Core tell
 * it. One more than before is certain only until the next import begins, so somebody asks before that.
 */
export const withSent = (
	begun: BegunImport,
	operations: readonly OperationProjection[],
): BegunImport => {
	const { sent, parts } = begun;
	if (!sent?.knownIds) return begun;
	const { part, count, knownIds } = sent;
	const batch = operations.find(
		({ kind, operationId }) =>
			kind === "importItems" && !knownIds.includes(operationId),
	);
	if (!batch) return { ...begun, sent: { ...sent, knownIds: null } };
	const underWay = { operationId: batch.operationId, count };
	return {
		...begun,
		sent: undefined,
		parts: parts.map((each, index) =>
			index !== part
				? each
				: {
						...each,
						next: each.next + count,
						underWay: [...each.underWay, underWay],
					},
		),
	};
};

/** Core has everything and sends it by itself, so nobody has to choose the file again. */
export const isHandedOver = ({ parts, total }: BegunImport): boolean =>
	parts.reduce((sum, { next }) => sum + next, 0) >= total;

/** How far one Vault of the file is, and where the rest of it goes. */
export interface PartMark extends Chosen {
	/** The Vaults that have the beginning of it, if somebody had to choose another one since. */
	earlierVaultIds: readonly string[];
	/** So many of its Items Core has accepted, or cannot save. */
	next: number;
	/** The batches among them of which nobody knows yet whether the Server has them. */
	underWay: readonly Batch[];
	/** So many of these did not come along. */
	missing: number;
	/** Of so many others nobody can say whether they did. They are not sent again. */
	unclear: number;
	/** The short form goes from its titles to the Vault. */
	isTidied: boolean;
	/** Core knows the Vault and its short form. */
	isReady: boolean;
}

/** Items that go to Core right now. If the page closes, only Core knows whether it has them. */
export interface SentItems {
	/** Which part they belong to. */
	part: number;
	count: number;
	/**
	 * The imports that Core knew before. One more means that it has these too. `null` once Core has shown
	 * none, because the next one can be of another file.
	 */
	knownIds: readonly string[] | null;
	/** So many Items that look like these were in the Vault before. */
	alike: number;
}

/** An import that is not done yet. */
export interface BegunImport {
	/** Of the file. Whoever chooses the same one again goes on. */
	hash: string;
	/** All its Items. */
	total: number;
	/** In the order of the file. */
	parts: readonly PartMark[];
	sent?: SentItems;
}

const notes = new AccountNotes<BegunImport>("begun_imports");

/** Without storage an import works too, but it cannot go on after the page was closed. */
export const begunImports = (accountId: string) => notes.of(accountId);
export const useBegunImports = (accountId: string | null) =>
	useAccountNotes(notes, accountId);

/** Calls back when some tab has gone on with an import. */
export const followImports = notes.subscribe;

const others = (accountId: string, hash: string) =>
	begunImports(accountId).filter((begun) => begun.hash !== hash);

/**
 * This Device remembers how far an import is, so that nothing comes twice. It keeps the hash of the file,
 * ids and numbers, and nothing that stands in the file.
 */
export const rememberImport = (accountId: string, begun: BegunImport) =>
	notes.write(accountId, [...others(accountId, begun.hash), begun]);

/** The import is done, or somebody does not want to go on with it. */
export const forgetImport = (accountId: string, hash: string) =>
	notes.write(accountId, others(accountId, hash));

const lockOf = (accountId: string) => `bittery:import:${accountId}`;

/**
 * One import into an Account at a time, whichever tab it is in: two of them would bring everything twice.
 * Answers whether this one could begin.
 */
export async function importAlone(
	accountId: string,
	work: () => Promise<void>,
): Promise<boolean> {
	return navigator.locks.request(
		lockOf(accountId),
		{ ifAvailable: true },
		async (lock) => {
			if (lock) await work();
			return lock !== null;
		},
	);
}

/** Answers once no tab imports into this Account any more. */
export const otherImportEnds = (accountId: string, signal: AbortSignal) =>
	navigator.locks.request(lockOf(accountId), { signal }, async () => {});

export async function hashOf(file: File): Promise<string> {
	const hash = await crypto.subtle.digest("SHA-256", await file.arrayBuffer());
	return Array.from(new Uint8Array(hash), (byte) =>
		byte.toString(16).padStart(2, "0"),
	).join("");
}

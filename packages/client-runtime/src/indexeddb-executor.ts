import type {
	ReplicaCommit,
	ReplicaPersistenceRequest,
	ReplicaPersistenceResponse,
	RowKind,
	StoredHead,
	StoredRow,
} from "../generated/persistence/contract.ts";
import {
	validateReplicaPersistenceRequest,
	validateReplicaPersistenceResponse,
} from "../generated/persistence/validator.js";
import {
	assertIndexedDbLayout,
	type IndexedDbStoreLayout,
	openIndexedDatabase,
} from "./indexeddb-lifecycle";

export const REPLICA_DATABASE = "bittery_replica";
/** Every other version is refused. The person resets their local data then. */
export const REPLICA_DATABASE_VERSION = 13;
const LAYOUT: readonly IndexedDbStoreLayout[] = [
	["heads", "accountId", []],
	["rows", ["accountId", "kind", "id"], []],
];
const STORES = LAYOUT.map(([name]) => name);
const KINDS: readonly RowKind[] = ["vault", "item", "operation", "deviceNotes"];

/** The local store in IndexedDB. It compares one mark and writes; Core decides the rest. */
export class IndexedDbReplicaExecutor {
	async invoke(requestJson: string): Promise<string> {
		const request: unknown = JSON.parse(requestJson);
		if (!validateReplicaPersistenceRequest(request))
			throw new Error("the request does not match the persistence contract");
		const database = await openReplicaDatabase();
		try {
			const response = await run(database, request);
			if (!validateReplicaPersistenceResponse(response))
				throw new Error("the response does not match the persistence contract");
			return JSON.stringify(response);
		} finally {
			database.close();
		}
	}
}

export function openReplicaDatabase(): Promise<IDBDatabase> {
	return openIndexedDatabase({
		name: REPLICA_DATABASE,
		version: REPLICA_DATABASE_VERSION,
		create(database) {
			for (const [name, keyPath] of LAYOUT)
				database.createObjectStore(name, { keyPath: keyPath as string });
		},
		validate: (database, upgrade) =>
			assertIndexedDbLayout(database, LAYOUT, upgrade),
	});
}

async function run(
	database: IDBDatabase,
	request: ReplicaPersistenceRequest,
): Promise<ReplicaPersistenceResponse> {
	switch (request.type) {
		case "load":
			return inTransaction(database, "readonly", (transaction) =>
				load(transaction, request.accountId),
			);
		case "loadHead":
			return inTransaction(database, "readonly", (transaction) =>
				loadHead(transaction, request.accountId),
			);
		case "commit":
			return inTransaction(database, "readwrite", (transaction) =>
				commit(transaction, request.commit),
			);
		case "deleteAccount":
			return inTransaction(database, "readwrite", async (transaction) => {
				transaction.objectStore("heads").delete(request.accountId);
				transaction.objectStore("rows").delete(rowsOf(request.accountId));
				return { type: "deleted" };
			});
		case "wipeDevice":
			return inTransaction(database, "readwrite", async (transaction) => {
				for (const store of STORES) transaction.objectStore(store).clear();
				return { type: "deleted" };
			});
	}
}

async function load(
	transaction: IDBTransaction,
	accountId: string,
): Promise<ReplicaPersistenceResponse> {
	const [head, rows] = await Promise.all([
		result(transaction.objectStore("heads").get(accountId)),
		result(transaction.objectStore("rows").getAll(rowsOf(accountId))),
	]);
	return {
		type: "loaded",
		head: head ? readHead(head) : null,
		rows: rows.filter((row) => KINDS.includes(row.kind)).map(readRow),
	};
}

async function loadHead(
	transaction: IDBTransaction,
	accountId: string,
): Promise<ReplicaPersistenceResponse> {
	const head = await result(transaction.objectStore("heads").get(accountId));
	return { type: "loadedHead", head: head ? readHead(head) : null };
}

async function commit(
	transaction: IDBTransaction,
	{ accountId, expectedMark, head, put, delete: gone }: ReplicaCommit,
): Promise<ReplicaPersistenceResponse> {
	const heads = transaction.objectStore("heads");
	const rows = transaction.objectStore("rows");
	const stored = await result(heads.get(accountId));
	if ((stored ? readHead(stored).mark : null) !== expectedMark)
		return { type: "committed", applied: false };
	heads.put({ accountId, ...head });
	for (const row of put) rows.put({ accountId, ...row });
	for (const { kind, id } of gone) rows.delete([accountId, kind, id]);
	return { type: "committed", applied: true };
}

/** Resolves only after everything is on the disk, or rejects and leaves everything as it was. */
async function inTransaction<T>(
	database: IDBDatabase,
	mode: IDBTransactionMode,
	work: (transaction: IDBTransaction) => Promise<T>,
): Promise<T> {
	const transaction = database.transaction(STORES, mode, {
		durability: "strict",
	});
	const completed = new Promise<void>((resolve, reject) => {
		transaction.oncomplete = () => resolve();
		transaction.onabort = () =>
			reject(transaction.error ?? new Error("the transaction was aborted"));
	});
	try {
		const answer = await work(transaction);
		await completed;
		return answer;
	} catch (error) {
		// One that has already ended cannot be aborted, and does not have to be.
		try {
			transaction.abort();
		} catch {}
		await completed.catch(() => undefined);
		throw error;
	}
}

/** An array sorts after every string, so this covers all kinds and ids of one Account. */
function rowsOf(accountId: string): IDBKeyRange {
	return IDBKeyRange.bound([accountId], [accountId, []]);
}

/** A damaged value counts as empty text, so that Core sees the row and decides. */
function text(value: unknown): string {
	return typeof value === "string" ? value : "";
}

function readHead(head: Record<string, unknown>): StoredHead {
	return { mark: text(head.mark), payload: text(head.payload) };
}

function readRow(row: Record<string, unknown>): StoredRow {
	return {
		kind: row.kind as RowKind,
		id: text(row.id),
		payload: text(row.payload),
	};
}

function result<T>(request: IDBRequest<T>): Promise<T> {
	return new Promise((resolve, reject) => {
		request.onsuccess = () => resolve(request.result);
		request.onerror = () => reject(request.error);
	});
}

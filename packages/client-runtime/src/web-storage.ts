import { openReplicaDatabase, REPLICA_DATABASE } from "./indexeddb-executor";
import { IndexedDbStorageError } from "./indexeddb-lifecycle";

const LOCK = "bittery:runtime-storage";
const TURN_LOCK = "bittery:runtime-server:";
/** A tab that sleeps keeps its turn, and one whose request hangs too. Neither is worth more. */
const TURN_WAIT_MS = 5_000;

/**
 * The browser database of one Worker, as Core's `LocalDatabases`. Every tab shares the lock while
 * its Runtime lives. A reset takes it alone, so it cannot delete changes another tab still accepts.
 */
export class WebStorage {
	#release?: () => Promise<void>;

	constructor(private readonly turnWaitMs = TURN_WAIT_MS) {}

	async open(): Promise<void> {
		await this.#acquire("shared");
		(await openReplicaDatabase()).close();
	}

	async claim(): Promise<void> {
		await this.#acquire("exclusive");
	}

	/** The next open creates the empty database. */
	async recreate(): Promise<void> {
		await deleteDatabase(REPLICA_DATABASE);
	}

	async turn(accountId: string): Promise<(() => void) | undefined> {
		const locks = globalThis.navigator?.locks;
		if (locks === undefined) return undefined;
		const take = (options: LockOptions) =>
			new Promise<(() => void) | undefined>((resolve) => {
				locks
					.request(
						TURN_LOCK + accountId,
						options,
						() => new Promise<void>(resolve),
					)
					// A stolen turn ends the same way, long after it was handed out.
					.catch(() => resolve(undefined));
			});
		// Otherwise everybody would wait again before every request, as long as that tab sleeps.
		return (
			(await take({ signal: AbortSignal.timeout(this.turnWaitMs) })) ??
			(await take({ steal: true }))
		);
	}

	async close(): Promise<void> {
		await this.#release?.();
		this.#release = undefined;
	}

	async #acquire(mode: LockMode): Promise<void> {
		await this.close();
		this.#release = await acquire(mode);
		if (this.#release === undefined) throw new IndexedDbStorageError("blocked");
	}
}

/** Resolves to the release function, or to undefined when another tab holds the lock. */
async function acquire(
	mode: LockMode,
): Promise<(() => Promise<void>) | undefined> {
	const locks = globalThis.navigator?.locks;
	if (locks === undefined) {
		if (mode === "shared") return async () => undefined;
		throw new IndexedDbStorageError("unavailable");
	}
	return new Promise((resolve, reject) => {
		const request = locks.request(LOCK, { mode, ifAvailable: true }, (lock) => {
			if (lock === null) return resolve(undefined);
			return new Promise<void>((release) => {
				resolve(async () => {
					release();
					await request;
				});
			});
		});
		request.catch(() => reject(new IndexedDbStorageError("unavailable")));
	});
}

function deleteDatabase(name: string): Promise<void> {
	return new Promise((resolve, reject) => {
		const request = indexedDB.deleteDatabase(name);
		request.onsuccess = () => resolve();
		request.onerror = () => reject(new IndexedDbStorageError("unavailable"));
		request.onblocked = () => reject(new IndexedDbStorageError("blocked"));
	});
}

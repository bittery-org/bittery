import { openAttachmentArtifactDatabase } from "./indexeddb-attachment-artifact-executor-internal";
import { openReplicaDatabase } from "./indexeddb-executor-internal";
import { IndexedDbStorageError } from "./indexeddb-lifecycle";
import { openVaultImageArtifactDatabase } from "./indexeddb-vault-image-artifact-executor";

const LOCK = "bittery:runtime-storage";
const DATABASES = [
	["bittery_replica", openReplicaDatabase],
	["bittery_attachment_artifacts", openAttachmentArtifactDatabase],
	["bittery-vault-image-artifacts", openVaultImageArtifactDatabase],
] as const;

/**
 * The browser databases of one Worker, as Core's `LocalDatabases`. Every tab shares the lock while
 * its Runtime lives. A reset takes it alone, so it cannot delete changes another tab still accepts.
 */
export class WebStorage {
	#release?: () => Promise<void>;
	constructor(private readonly closeStores: () => Promise<void>) {}

	async open(): Promise<void> {
		await this.#acquire("shared");
		for (const [, open] of DATABASES) (await open()).close();
	}

	async claim(): Promise<void> {
		await this.#acquire("exclusive");
	}

	/** The next open creates the empty databases. */
	async recreate(): Promise<void> {
		for (const [name] of DATABASES) await deleteDatabase(name);
	}

	async close(): Promise<void> {
		await this.closeStores();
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

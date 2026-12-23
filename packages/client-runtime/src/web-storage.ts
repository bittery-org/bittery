import { openAttachmentArtifactDatabase } from "./indexeddb-attachment-artifact-executor-internal";
import { openReplicaDatabase } from "./indexeddb-executor-internal";
import { openVaultImageArtifactDatabase } from "./indexeddb-vault-image-artifact-executor";

/** The browser databases of one Worker. */
export class WebStorage {
	constructor(private readonly closeStores: () => Promise<void>) {}

	/** Opens every database once, so an unreadable one stops the start instead of later work. */
	async open(signal?: AbortSignal): Promise<void> {
		for (const open of [
			openReplicaDatabase,
			openAttachmentArtifactDatabase,
			openVaultImageArtifactDatabase,
		]) {
			signal?.throwIfAborted();
			(await open()).close();
		}
	}

	close(): Promise<void> {
		return this.closeStores();
	}
}

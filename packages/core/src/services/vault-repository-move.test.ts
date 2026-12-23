import { beforeEach, describe, expect, it } from "bun:test";
import type { CryptoPort } from "@bittery/crypto-port";
import { toEncryptedPayload } from "@bittery/shared/item-mapping";
import { cachedItem as buildCachedItem } from "@bittery/shared/testing/item-fixtures";
import type { AccountStore, ItemCache } from "@bittery/storage";
import { createItemCache } from "@bittery/storage";
import { createInMemoryRecordPort } from "@bittery/storage/testing";
import type { CachedEncryptedItem } from "@bittery/types";
import {
	accountMetadata,
	createTestAccountStore,
} from "../testing/account-store-harness";
import { AccountVaultReplica as VaultRepository } from "./account-vault-replica";
import {
	createAttachmentKeyEnvelope,
	decryptAttachmentParts,
	encryptAttachmentParts,
	storedAttachmentScope,
	unwrapAttachmentKey,
} from "./attachment-crypto";
import {
	getTravelModeEnforcer,
	resetTravelModeEnforcerForTests,
} from "./travel-mode-enforcer";
import { createVaultCrypto, type VaultCrypto } from "./vault-crypto";

const ACCOUNT_ID = "acc-1";
const USER_ID = `user-${ACCOUNT_ID}`;

function vaultKey(vaultId: string, vaultName: string) {
	return {
		vaultId,
		vaultName,
		vaultType: "team" as const,
		vaultIcon: "lock",
		vaultImageUrl: null,
		encryptedVaultKey: "",
		keyVersion: 1,
		role: "owner" as const,
	};
}

async function setup(): Promise<{
	repo: VaultRepository;
	storage: AccountStore;
	itemCache: ItemCache;
	crypto: CryptoPort;
	vaultCrypto: VaultCrypto;
}> {
	const { store, crypto } = await createTestAccountStore();
	const recordPort = createInMemoryRecordPort();
	const itemCache = createItemCache({ port: recordPort });
	await itemCache.initialize();

	await store.addAccount(accountMetadata({ accountId: ACCOUNT_ID }));
	await store.storeServerUrl("https://bittery.test", ACCOUNT_ID);
	const masterUnlockKey = await crypto.importKey(new Uint8Array(32));
	await store.setMasterUnlockKey(masterUnlockKey, ACCOUNT_ID);
	const vaultCrypto = createVaultCrypto({ crypto, storage: store });
	const entries = [];
	for (const [vaultId, name] of [
		["vault_1", "Source Vault"],
		["vault_2", "Target Vault"],
	] as const) {
		const key = await crypto.importKey(
			new TextEncoder().encode(`key of ${vaultId}`),
		);
		try {
			entries.push({
				...vaultKey(vaultId, name),
				encryptedVaultKey: await vaultCrypto.wrapVaultKeyForOwner({
					vaultKey: key,
					masterUnlockKey,
					vaultId,
					userId: USER_ID,
					keyVersion: 1,
				}),
			});
		} finally {
			await crypto.destroyKey(key);
		}
	}
	await store.storeVaultKeys(entries, ACCOUNT_ID);

	await getTravelModeEnforcer(store, itemCache).applyConfig(ACCOUNT_ID, {
		enabled: false,
		hiddenVaultIds: [],
	});

	const repo = new VaultRepository(
		crypto,
		vaultCrypto,
		store,
		itemCache,
		ACCOUNT_ID,
		"https://bittery.test",
		"user@bittery.test",
	);

	return { repo, storage: store, itemCache, crypto, vaultCrypto };
}

async function cachedItem(
	vaultCrypto: VaultCrypto,
	crypto: CryptoPort,
	vaultId: string,
	version: number,
): Promise<CachedEncryptedItem> {
	const key = await vaultCrypto.getVaultKey({
		vaultId,
		accountId: ACCOUNT_ID,
		userId: USER_ID,
	});
	if (!key) throw new Error("Missing test vault key");
	const encrypted = await vaultCrypto.encryptItem(
		JSON.stringify({ title: "Item" }),
		key,
		{ vaultId, itemId: "item_1", version, userId: USER_ID },
	);
	await crypto.destroyKey(key);
	return buildCachedItem({
		id: "item_1",
		vaultId,
		category: "login",
		favorite: false,
		encryptedData: encrypted.ciphertext,
		encryptionIv: encrypted.iv,
		encryptionAlgorithm: encrypted.algorithm,
		version,
		lastModifiedBy: USER_ID,
		encryptionVersion: version,
		encryptedByUserId: USER_ID,
		createdAt: "2026-08-01T00:00:00.000Z",
		updatedAt: "2026-08-01T00:00:00.000Z",
		deletedAt: null,
	});
}

/** Queues and projects a Move the way the Item command does. */
async function move(
	repo: VaultRepository,
	sourceVaultId: string,
	targetVaultId: string,
): Promise<void> {
	const item = repo.getById("item_1");
	if (!item) throw new Error("Missing test item");
	const encrypted = await repo.encryptWithVaultKey(
		targetVaultId,
		{ title: "Item" },
		{ itemId: item.id, version: item.version + 1, userId: USER_ID },
	);
	await repo.applyItemCommand({
		accountId: ACCOUNT_ID,
		id: `move-to-${targetVaultId}`,
		type: "move",
		entityId: item.id,
		vaultId: sourceVaultId,
		targetVaultId,
		encryptedPayload: toEncryptedPayload(encrypted),
		attachments: await repo.resealAttachments(item.id, targetVaultId),
		baseVersion: item.version,
		timestamp: item.version,
		retryCount: 0,
	});
}

describe("a moved Item with a file", () => {
	beforeEach(() => {
		resetTravelModeEnforcerForTests();
	});

	it("opens its uploaded file in every Vault it moves to", async () => {
		const { repo, vaultCrypto, crypto } = await setup();
		const vaultKeyOf = async (vaultId: string) => {
			const key = await vaultCrypto.getVaultKey({
				vaultId,
				accountId: ACCOUNT_ID,
				userId: USER_ID,
			});
			if (!key) throw new Error("Missing test vault key");
			return key;
		};
		const file = {
			base64File: "ZmlsZQ==",
			name: "secret.txt",
			contentType: "text/plain",
		};
		const scope = {
			vaultId: "vault_1",
			blobVaultId: "vault_1",
			attachmentId: "attachment_1",
			userId: USER_ID,
			envelopeVersion: 1,
		};
		const envelope = await createAttachmentKeyEnvelope(
			vaultCrypto,
			await vaultKeyOf("vault_1"),
			scope,
		);
		const { blobEnvelope, ...metadata } = await encryptAttachmentParts(
			vaultCrypto,
			envelope.key,
			scope,
			file,
		);
		await repo.upsertEncrypted(
			{
				...(await cachedItem(vaultCrypto, crypto, "vault_1", 1)),
				attachments: [
					{
						id: "attachment_1",
						itemId: "item_1",
						vaultId: "vault_1",
						blobVaultId: "vault_1",
						storageKey: "object_1",
						fileSize: 4,
						uploadedBy: USER_ID,
						createdAt: "2026-08-01T00:00:00.000Z",
						...envelope.encryptedAttachmentKey,
						...metadata,
					},
				],
			},
			ACCOUNT_ID,
		);

		for (const [source, target] of [
			["vault_1", "vault_2"],
			["vault_2", "vault_1"],
		] as const) {
			await move(repo, source, target);
			const attachment = repo.getById("item_1")?.attachments?.[0];
			if (!attachment) throw new Error("The moved Item lost its file");
			expect(attachment).toMatchObject({
				vaultId: target,
				blobVaultId: "vault_1",
				storageKey: "object_1",
			});
			const moved = storedAttachmentScope(attachment);
			const key = await unwrapAttachmentKey(
				vaultCrypto,
				await vaultKeyOf(target),
				moved,
				attachment,
			);
			expect(
				await decryptAttachmentParts(vaultCrypto, key, moved, {
					...attachment,
					blobEnvelope,
				}),
			).toEqual(file);
		}
	});
});

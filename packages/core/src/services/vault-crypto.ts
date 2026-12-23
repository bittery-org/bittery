/**
 * `VaultCrypto` — the deep module above `CryptoPort`.
 *
 * `CryptoPort` is dumb marshalling and the Rust core is the algorithms; everything in
 * between — which key opens which value, what gets bound into the AAD, what a wrapped vault
 * key looks like on the wire, which KDF profiles this client will accept — is policy, and it
 * lives here so that exactly one implementation of it exists. Before this module the four
 * platform adapters each carried a copy of the vault-key wrap context inside `encrypt()`,
 * so the envelope format was defined four times and enforced nowhere.
 *
 * ## `KeyRef` ownership
 *
 * A `KeyRef` has a lifetime that no type carries, so the rules are stated once, here:
 *
 * - Every `KeyRef` this module **returns** is fresh and belongs to the caller, who must
 *   `destroyKey` it. That includes every vault key: unwrapping mints a new ref each time,
 *   nothing is cached, and two calls for the same vault produce two independent refs.
 * - Every `KeyRef` this module **takes** stays the caller's. Nothing here destroys an
 *   argument.
 * - The master unlock key read from the store is the **store's**, borrowed for the length of
 *   one call and never destroyed here. `AccountStore.getMasterUnlockKey` hands back the ref
 *   it owns until the account locks, whereas `AccountStore.decryptStoredMasterUnlockKey`
 *   mints one the *caller* must destroy — this module only ever uses the former, so it can
 *   never destroy a key the store still believes it owns.
 */

import type {
	CryptoPort,
	DecryptManyResult,
	EncryptedData,
	EncryptionContext,
	KdfProfile,
	KeyRef,
} from "@bittery/crypto-port";
import { validateKdfProfileOrThrow } from "@bittery/shared/kdf-policy";
import type { CachedEncryptedItem } from "@bittery/types";

// ============================================================================
// The encryption contexts (AAD)
// ============================================================================

/**
 * Every ciphertext in a vault is bound to the entity it belongs to, so a ciphertext moved
 * from one item, field or vault to another fails to decrypt instead of silently opening.
 * These builders are the only place that binding is spelled out.
 *
 * An item has two of them and they are deliberately not interchangeable:
 *
 * - **Writing** binds the revision the ciphertext is *about to become* — `existing.version + 1`,
 *   a number no record carries yet — so the writer states it. That is {@link ItemWriteScope}.
 * - **Reading** binds the revision the ciphertext was *sealed at*, which the stored record
 *   already carries. Readers therefore hand over the record ({@link StoredItemBinding}) and
 *   the fields are pulled from it, because a reader who retypes them can pair one item's
 *   ciphertext with another item's binding and lose that plaintext permanently.
 *
 * `encryptionVersion` is not `version`: a bump for optimistic concurrency leaves the
 * ciphertext alone, so the two drift apart as a matter of course.
 */

/** Where a *new* ciphertext will sit — the revision being written, not one already stored. */
export interface ItemWriteScope {
	vaultId: string;
	itemId: string;
	version: number;
	userId: string;
}

/**
 * The stored fields an item's AAD was bound to. Read paths pass the record itself, so the
 * compiler pulls these four rather than the programmer.
 */
export type StoredItemBinding = Pick<
	CachedEncryptedItem,
	"id" | "vaultId" | "encryptionVersion" | "encryptedByUserId"
>;

/** A stored item's ciphertext together with the binding it was sealed under. */
export type StoredItemCiphertext = StoredItemBinding &
	Pick<
		CachedEncryptedItem,
		"encryptedData" | "encryptionIv" | "encryptionAlgorithm"
	>;

interface AttachmentContextInput {
	vaultId: string;
	/** The Vault the file was uploaded to. A Move keeps it. */
	blobVaultId: string;
	attachmentId: string;
	userId: string;
	envelopeVersion: number;
}

interface VaultKeyContextInput {
	vaultId: string;
	userId: string;
	keyVersion: number;
}

/** The `entityId` of a wrapped vault key, and the marker its wrap context must carry. */
export const VAULT_KEY_WRAP_PURPOSE = "vault-key-wrap";

function normalizeVersion(version: number): number {
	if (!Number.isFinite(version) || version < 1) {
		return 1;
	}
	return Math.floor(version);
}

/**
 * Not exported: `encryptItem` is the only way to bind a write context, so nobody can seal a
 * ciphertext against a context this module never saw.
 */
function buildItemEncryptionContext(scope: ItemWriteScope): EncryptionContext {
	return {
		vaultId: scope.vaultId,
		entityId: scope.itemId,
		entityType: "item",
		version: normalizeVersion(scope.version),
		userId: scope.userId,
	};
}

/** The stored ciphertext triple, read off the record beside the binding it belongs to. */
function storedItemData(item: StoredItemCiphertext): EncryptedData {
	return {
		ciphertext: item.encryptedData,
		iv: item.encryptionIv,
		algorithm: item.encryptionAlgorithm,
	};
}

/**
 * Rebuilds the context a stored item was sealed under, from the record itself. Exported for
 * key rotation, which re-encrypts under the binding each item already has.
 */
export function buildStoredItemEncryptionContext(
	item: StoredItemBinding,
): EncryptionContext {
	return buildItemEncryptionContext({
		vaultId: item.vaultId,
		itemId: item.id,
		version: item.encryptionVersion,
		userId: item.encryptedByUserId,
	});
}

export function buildAttachmentNameEncryptionContext(
	input: AttachmentContextInput,
): EncryptionContext {
	return {
		vaultId: input.vaultId,
		entityId: input.attachmentId,
		entityType: "attachment_name",
		// Key rotation rewraps only the Attachment-key envelope; payload AAD stays stable.
		version: 1,
		userId: input.userId,
	};
}

export function buildAttachmentContentTypeEncryptionContext(
	input: AttachmentContextInput,
): EncryptionContext {
	return {
		vaultId: input.vaultId,
		entityId: input.attachmentId,
		entityType: "attachment_content_type",
		version: 1,
		userId: input.userId,
	};
}

export function buildAttachmentBlobEncryptionContext(
	input: AttachmentContextInput,
): EncryptionContext {
	return {
		vaultId: input.blobVaultId,
		entityId: input.attachmentId,
		entityType: "attachment_blob",
		version: 1,
		userId: input.userId,
	};
}

export function buildAttachmentKeyEncryptionContext(
	input: AttachmentContextInput,
): EncryptionContext {
	return {
		vaultId: input.vaultId,
		entityId: input.attachmentId,
		entityType: "attachment_key",
		version: normalizeVersion(input.envelopeVersion),
		userId: input.userId,
	};
}

function buildVaultKeyEncryptionContext(
	input: VaultKeyContextInput,
): EncryptionContext {
	return {
		vaultId: input.vaultId,
		entityId: VAULT_KEY_WRAP_PURPOSE,
		entityType: "vault_key",
		version: input.keyVersion,
		userId: input.userId,
	};
}

// ============================================================================
// The wrapped vault key envelope
// ============================================================================

/**
 * The wire form of a vault key wrapped under its owner's master unlock key: an
 * `EncryptedData` plus the context the AAD was built from, so a reader can rebuild that
 * context before it has anything else to go on. The core writes this JSON
 * (`key_rotation.rs`); this module only reads it and asks the port to produce it.
 */
interface WrappedVaultKey {
	ciphertext: string;
	iv: string;
	algorithm: string;
	context: {
		vaultId: string;
		userId: string;
		keyVersion: number;
		purpose: string;
	};
}

/**
 * Whether this vault key is wrapped under the account's master unlock key (the owner's own
 * copy, a JSON envelope) rather than RSA-wrapped for a member (bare base64).
 */
export function isOwnerWrappedVaultKey(encryptedVaultKey: string): boolean {
	try {
		const parsed = JSON.parse(encryptedVaultKey) as {
			ciphertext?: unknown;
			iv?: unknown;
		};
		return (
			typeof parsed === "object" &&
			parsed !== null &&
			typeof parsed.ciphertext === "string" &&
			typeof parsed.iv === "string"
		);
	} catch {
		return false;
	}
}

// ============================================================================
// Public surface
// ============================================================================

/**
 * What `VaultCrypto` needs from the account store — a strict subset of `AccountStore`, so
 * that this module can be exercised without one and cannot reach for anything else.
 */
export interface VaultCryptoStore {
	getVaultKeys(accountId?: string): Promise<Array<{
		vaultId: string;
		encryptedVaultKey: string;
		keyVersion: number;
	}> | null>;
	/** The store owns this ref: borrow it, never destroy it. */
	getMasterUnlockKey(accountId?: string): Promise<KeyRef | null>;
	getEncryptedPrivateKey(accountId?: string): Promise<string | null>;
	getStoredSessionData(accountId?: string): Promise<{ userId: string } | null>;
	getPinnedKdfProfile(accountId: string): Promise<KdfProfile | null>;
}

export interface VaultCryptoDeps {
	crypto: CryptoPort;
	storage: VaultCryptoStore;
}

export type AttachmentScope = AttachmentContextInput;

export type AttachmentField = "name" | "contentType" | "blob";

export interface DecryptStoredItemRequest {
	item: StoredItemCiphertext;
	vaultKey: KeyRef;
}

export interface EncryptedAttachmentMetaInput {
	encryptedName: string;
	encryptedContentType: string;
	encryptionIv: string;
	encryptedContentTypeIv: string;
	encryptionAlgorithm: string;
}

export interface DeriveAccountKeysInput {
	accountPassword: string;
	secretKey: string;
	email: string;
	/** The server's login profile. Validated against local policy and the pin first. */
	profile: KdfProfile;
	/** Pins are per account; omit for a signup, which has no account to pin against yet. */
	accountId?: string;
}

export interface DerivedAccountKeys {
	/** The auth key rendered for SRP. The auth key ref itself is destroyed before returning. */
	srpPassword: string;
	/** Caller owns this and must destroy it. */
	masterUnlockKey: KeyRef;
}

export interface UnwrapVaultKeyInput {
	encryptedVaultKey: string;
	/** Borrowed, not consumed. */
	masterUnlockKey: KeyRef;
	/** Needed only for an RSA-wrapped (shared) vault key. */
	encryptedPrivateKey?: string | null;
	/** When given, the wrap context must name this vault, or the key is refused. */
	expectedVaultId?: string;
	/** When given, the wrap context must name this user, or the key is refused. */
	expectedUserId?: string;
}

export interface WrapVaultKeyForOwnerInput {
	/** Borrowed, not consumed. */
	vaultKey: KeyRef;
	/** Borrowed, not consumed. */
	masterUnlockKey: KeyRef;
	vaultId: string;
	userId: string;
	keyVersion: number;
}

export interface StoredVaultKeyInput {
	encryptedVaultKey: string;
	vaultId?: string;
	userId?: string;
	accountId?: string;
}

export interface VaultCrypto {
	// --- account keys ---

	/**
	 * Runs the account KDF for a login, an unlock or a password change.
	 *
	 * The KDF profile is validated against local policy and the account's pin **before** any
	 * derivation runs, so a server that offers a weakened profile is refused rather than
	 * merely noticed. The auth key never escapes: it is rendered to the SRP password and
	 * destroyed here, and so is the master key once the recovery envelope is sealed.
	 */
	deriveAccountKeys(input: DeriveAccountKeysInput): Promise<DerivedAccountKeys>;

	/** Accepts the profile or throws. Pins are read from the store when `accountId` is given. */
	validateKdfProfile(
		profile: KdfProfile,
		accountId?: string,
	): Promise<KdfProfile>;

	// --- vault keys ---

	/** `null` when this account has no key for that vault; otherwise a fresh ref to destroy. */
	getVaultKey(input: {
		vaultId: string;
		userId?: string;
		accountId?: string;
	}): Promise<KeyRef | null>;

	/**
	 * As {@link getVaultKey}, with the version of the key. Whatever is sealed under the key
	 * names this version, and the Server refuses it once the key has been replaced.
	 */
	getVersionedVaultKey(input: {
		vaultId: string;
		userId?: string;
		accountId?: string;
	}): Promise<{ key: KeyRef; keyVersion: number } | null>;

	/** As {@link getVaultKey}, for a wrapped key the caller already holds. */
	unwrapStoredVaultKey(input: StoredVaultKeyInput): Promise<KeyRef>;

	/** The store-free form: everything it needs is passed in. */
	unwrapVaultKey(input: UnwrapVaultKeyInput): Promise<KeyRef>;

	/**
	 * Wraps a vault key for its owner, returning the envelope to persist verbatim. This is
	 * the ONLY way to produce one: `CryptoPort.encrypt` binds a context into the AAD but
	 * writes nothing alongside the ciphertext, so a vault key encrypted through it directly
	 * would be unreadable.
	 */
	wrapVaultKeyForOwner(input: WrapVaultKeyForOwnerInput): Promise<string>;

	// --- item payloads ---

	/**
	 * Seals a new revision. The scope's `version` is the revision this ciphertext will be
	 * stored as, which is why it is stated rather than read off a record.
	 */
	encryptItem(
		plaintext: string,
		vaultKey: KeyRef,
		scope: ItemWriteScope,
	): Promise<EncryptedData>;

	/** Opens a stored item under the binding its own record carries. */
	decryptStoredItem(
		item: StoredItemCiphertext,
		vaultKey: KeyRef,
	): Promise<string>;

	/** One port round trip for the whole batch; results keep request order and item ids. */
	decryptStoredItems(
		requests: readonly DecryptStoredItemRequest[],
	): Promise<readonly DecryptManyResult[]>;

	encryptAttachment(
		plaintext: string,
		vaultKey: KeyRef,
		scope: AttachmentScope,
		field: AttachmentField,
	): Promise<EncryptedData>;

	decryptAttachment(
		data: EncryptedData,
		vaultKey: KeyRef,
		scope: AttachmentScope,
		field: AttachmentField,
	): Promise<string>;

	decryptAttachmentMeta(
		encrypted: EncryptedAttachmentMetaInput,
		vaultKey: KeyRef,
		scope: AttachmentScope,
	): Promise<{ name: string; contentType: string }>;

	/** Mints a fresh Attachment key; the caller owns it until it is retired. */
	generateAttachmentKey(): Promise<KeyRef>;

	/** Retires a caller-owned Attachment key. */
	destroyAttachmentKey(key: KeyRef): Promise<void>;

	/** Wraps an Attachment key under the Vault key without exposing either key's bytes. */
	wrapAttachmentKey(
		attachmentKey: KeyRef,
		vaultKey: KeyRef,
		scope: AttachmentScope,
	): Promise<EncryptedData>;

	/** Opens an authenticated Attachment-key envelope as a fresh ref owned by the caller. */
	unwrapAttachmentKey(
		encryptedAttachmentKey: EncryptedData,
		vaultKey: KeyRef,
		scope: AttachmentScope,
	): Promise<KeyRef>;

	// --- the account's RSA private key ---

	/** The PEM, decrypted under the master unlock key it was stored against. */
	decryptPrivateKey(
		encryptedPrivateKey: string,
		masterUnlockKey: KeyRef,
	): Promise<string>;
}

export function createVaultCrypto(deps: VaultCryptoDeps): VaultCrypto {
	const { crypto, storage } = deps;

	async function decryptBoundToContext(
		data: EncryptedData,
		key: KeyRef,
		context: EncryptionContext,
	): Promise<string> {
		return crypto.decrypt(data, key, context);
	}

	function parseEncryptedData(serialized: string): EncryptedData {
		return JSON.parse(serialized) as EncryptedData;
	}

	function attachmentContext(
		scope: AttachmentScope,
		field: AttachmentField,
	): EncryptionContext {
		switch (field) {
			case "name":
				return buildAttachmentNameEncryptionContext(scope);
			case "contentType":
				return buildAttachmentContentTypeEncryptionContext(scope);
			case "blob":
				return buildAttachmentBlobEncryptionContext(scope);
		}
	}

	async function unwrapVaultKey({
		encryptedVaultKey,
		masterUnlockKey,
		encryptedPrivateKey,
		expectedVaultId,
		expectedUserId,
	}: UnwrapVaultKeyInput): Promise<KeyRef> {
		if (isOwnerWrappedVaultKey(encryptedVaultKey)) {
			const wrapped = JSON.parse(encryptedVaultKey) as WrappedVaultKey;
			const wrapContext = wrapped.context;
			if (!wrapContext) {
				throw new Error("Missing vault key wrap context");
			}
			if (wrapContext.purpose !== VAULT_KEY_WRAP_PURPOSE) {
				throw new Error("Invalid vault key wrap purpose");
			}
			if (
				!Number.isInteger(wrapContext.keyVersion) ||
				wrapContext.keyVersion < 1
			) {
				throw new Error("Invalid vault key wrap version");
			}
			if (expectedVaultId && wrapContext.vaultId !== expectedVaultId) {
				throw new Error("Vault key wrap vault mismatch");
			}
			if (expectedUserId && wrapContext.userId !== expectedUserId) {
				throw new Error("Vault key wrap user mismatch");
			}

			const encryptedData = {
				ciphertext: wrapped.ciphertext,
				iv: wrapped.iv,
				algorithm: wrapped.algorithm,
			};
			const context = buildVaultKeyEncryptionContext({
				vaultId: wrapContext.vaultId,
				userId: wrapContext.userId,
				keyVersion: wrapContext.keyVersion,
			});
			return crypto.unwrapKey(encryptedData, masterUnlockKey, context);
		}

		if (!encryptedPrivateKey) {
			throw new Error(
				"Encrypted private key not available. Please log in again.",
			);
		}

		return crypto.decryptRsaWrappedKey(
			encryptedVaultKey,
			parseEncryptedData(encryptedPrivateKey),
			masterUnlockKey,
			null,
		);
	}

	async function getVersionedVaultKey({
		vaultId,
		userId,
		accountId,
	}: {
		vaultId: string;
		userId?: string;
		accountId?: string;
	}): Promise<{ key: KeyRef; keyVersion: number } | null> {
		const vaultKeys = await storage.getVaultKeys(accountId);
		const entry = vaultKeys?.find((vaultKey) => vaultKey.vaultId === vaultId);
		if (!entry) {
			return null;
		}
		const key = await unwrapStoredVaultKey({
			encryptedVaultKey: entry.encryptedVaultKey,
			vaultId,
			userId,
			accountId,
		});
		return { key, keyVersion: entry.keyVersion };
	}

	async function unwrapStoredVaultKey({
		encryptedVaultKey,
		vaultId,
		userId,
		accountId,
	}: StoredVaultKeyInput): Promise<KeyRef> {
		const masterUnlockKey = await storage.getMasterUnlockKey(accountId);
		if (!masterUnlockKey) {
			throw new Error("Master Unlock Key not available. Please log in again.");
		}

		return unwrapVaultKey({
			encryptedVaultKey,
			masterUnlockKey,
			encryptedPrivateKey: await storage.getEncryptedPrivateKey(accountId),
			expectedVaultId: vaultId,
			expectedUserId:
				userId ??
				(await storage.getStoredSessionData(accountId))?.userId ??
				undefined,
		});
	}

	return {
		async validateKdfProfile(
			profile: KdfProfile,
			accountId?: string,
		): Promise<KdfProfile> {
			const pinned = accountId
				? await storage.getPinnedKdfProfile(accountId)
				: null;
			validateKdfProfileOrThrow(profile, pinned);
			return profile;
		},

		async deriveAccountKeys(
			input: DeriveAccountKeysInput,
		): Promise<DerivedAccountKeys> {
			const pinned = input.accountId
				? await storage.getPinnedKdfProfile(input.accountId)
				: null;
			validateKdfProfileOrThrow(input.profile, pinned);

			const masterKey = await crypto.deriveMasterKey(
				input.accountPassword,
				input.secretKey,
				input.email,
				input.profile,
			);
			let masterUnlockKey: KeyRef | null = null;
			try {
				const derivedKeys = await crypto.deriveKeysFromMasterKey(
					masterKey,
					input.email,
				);
				masterUnlockKey = derivedKeys.masterUnlockKey;
				let srpPassword: string;
				try {
					srpPassword = await crypto.deriveSrpPassword(derivedKeys.authKey);
				} finally {
					await crypto.destroyKey(derivedKeys.authKey);
				}

				const result: DerivedAccountKeys = {
					srpPassword,
					masterUnlockKey,
				};
				masterUnlockKey = null;
				return result;
			} finally {
				if (masterUnlockKey) {
					await crypto.destroyKey(masterUnlockKey);
				}
				await crypto.destroyKey(masterKey);
			}
		},

		async getVaultKey(input): Promise<KeyRef | null> {
			return (await getVersionedVaultKey(input))?.key ?? null;
		},

		getVersionedVaultKey,

		unwrapStoredVaultKey,

		unwrapVaultKey,

		async wrapVaultKeyForOwner({
			vaultKey,
			masterUnlockKey,
			vaultId,
			userId,
			keyVersion,
		}: WrapVaultKeyForOwnerInput): Promise<string> {
			return crypto.encryptVaultKeyWithMuk(
				vaultKey,
				masterUnlockKey,
				vaultId,
				userId,
				keyVersion,
			);
		},

		async encryptItem(
			plaintext: string,
			vaultKey: KeyRef,
			scope: ItemWriteScope,
		): Promise<EncryptedData> {
			return crypto.encrypt(
				plaintext,
				vaultKey,
				buildItemEncryptionContext(scope),
			);
		},

		async decryptStoredItem(
			item: StoredItemCiphertext,
			vaultKey: KeyRef,
		): Promise<string> {
			return decryptBoundToContext(
				storedItemData(item),
				vaultKey,
				buildStoredItemEncryptionContext(item),
			);
		},

		async decryptStoredItems(
			requests: readonly DecryptStoredItemRequest[],
		): Promise<readonly DecryptManyResult[]> {
			return crypto.decryptMany(
				requests.map(({ item, vaultKey }) => ({
					id: item.id,
					data: storedItemData(item),
					key: vaultKey,
					context: buildStoredItemEncryptionContext(item),
				})),
			);
		},

		async encryptAttachment(
			plaintext: string,
			vaultKey: KeyRef,
			scope: AttachmentScope,
			field: AttachmentField,
		): Promise<EncryptedData> {
			return crypto.encrypt(
				plaintext,
				vaultKey,
				attachmentContext(scope, field),
			);
		},

		async decryptAttachment(
			data: EncryptedData,
			vaultKey: KeyRef,
			scope: AttachmentScope,
			field: AttachmentField,
		): Promise<string> {
			return decryptBoundToContext(
				data,
				vaultKey,
				attachmentContext(scope, field),
			);
		},

		async decryptAttachmentMeta(
			encrypted: EncryptedAttachmentMetaInput,
			vaultKey: KeyRef,
			scope: AttachmentScope,
		): Promise<{ name: string; contentType: string }> {
			const [name, contentType] = await Promise.all([
				decryptBoundToContext(
					{
						ciphertext: encrypted.encryptedName,
						iv: encrypted.encryptionIv,
						algorithm: encrypted.encryptionAlgorithm,
					},
					vaultKey,
					buildAttachmentNameEncryptionContext(scope),
				),
				decryptBoundToContext(
					{
						ciphertext: encrypted.encryptedContentType,
						iv: encrypted.encryptedContentTypeIv,
						algorithm: encrypted.encryptionAlgorithm,
					},
					vaultKey,
					buildAttachmentContentTypeEncryptionContext(scope),
				),
			]);
			return { name, contentType };
		},

		async generateAttachmentKey() {
			return crypto.generateEncryptionKey();
		},

		async destroyAttachmentKey(key) {
			await crypto.destroyKey(key);
		},

		async wrapAttachmentKey(attachmentKey, vaultKey, scope) {
			return crypto.wrapKey(
				attachmentKey,
				vaultKey,
				buildAttachmentKeyEncryptionContext(scope),
			);
		},

		async unwrapAttachmentKey(encryptedAttachmentKey, vaultKey, scope) {
			return crypto.unwrapKey(
				encryptedAttachmentKey,
				vaultKey,
				buildAttachmentKeyEncryptionContext(scope),
			);
		},

		async decryptPrivateKey(
			encryptedPrivateKey: string,
			masterUnlockKey: KeyRef,
		): Promise<string> {
			return crypto.decrypt(
				parseEncryptedData(encryptedPrivateKey),
				masterUnlockKey,
				null,
			);
		},
	};
}

import { describe, expect, test } from "bun:test";
import {
	ApiError,
	type CreateItemOperationOutcome,
} from "@bittery/api-contract";
import { serverEncryptedItem } from "@bittery/shared/testing/item-fixtures";
import {
	OutboundQueue,
	type OutboundQueueApiClient,
	type PendingMutation,
	SemanticOperationRejected,
} from "../outbound-queue";
import { createSyncManager } from "../sync-manager";
import { type SyncApiClient, SyncOrchestrator } from "../sync-orchestrator";
import type {
	ItemCommandProjection,
	SemanticItemCommandExecutor,
	SyncEvent,
	SyncOrchestratorReplica,
	SyncStorage,
} from "../types";

type SyncTestReplica = SyncOrchestratorReplica &
	ItemCommandProjection &
	SemanticItemCommandExecutor;

/**
 * This integration double implements all three narrow ports because these tests
 * exercise their composition. Individual production consumers receive one port.
 */
function stubItemCache(
	overrides: Partial<SyncTestReplica> = {},
): SyncTestReplica {
	return {
		upsertCachedItem: async () => undefined,
		removeCachedItem: async () => undefined,
		upsertCachedVault: async () => undefined,
		removeCachedVault: async () => undefined,
		clearItemCache: async () => undefined,
		syncVaultKeys: async () => undefined,
		replaceItemId: () => undefined,
		applyItemCommand: async () => undefined,
		executeSemanticItemCommand: async () => undefined,
		discardItemCommandAcknowledgedElsewhere: async () => undefined,
		preserveItemConflict: async () => undefined,
		rejectItemCommand: async () => undefined,
		acknowledgeItemCommand: async () => undefined,
		...overrides,
	};
}

class MemoryStorage implements SyncStorage {
	protected readonly data = new Map<string, unknown>();
	private updateTail: Promise<void> = Promise.resolve();

	async get<T>(key: string): Promise<T | null> {
		return (this.data.get(key) as T | undefined) ?? null;
	}

	async set<T>(key: string, value: T): Promise<void> {
		this.data.set(key, value);
	}

	async remove(key: string): Promise<void> {
		this.data.delete(key);
	}

	async update<T>(
		key: string,
		updater: (current: T | null) => T | null,
	): Promise<T | null> {
		let result: T | null = null;
		const update = this.updateTail.then(() => {
			const current = (this.data.get(key) as T | undefined) ?? null;
			result = updater(structuredClone(current));
			if (result === null) {
				this.data.delete(key);
			} else {
				this.data.set(key, structuredClone(result));
			}
		});
		this.updateTail = update.catch(() => undefined);
		await update;
		return structuredClone(result);
	}
}

class GatedStorage extends MemoryStorage {
	private releaseWrite: (() => void) | undefined;
	readonly writeStarted = new Promise<void>((resolve) => {
		this.releaseWrite = resolve;
	});
	private readonly writeGate = Promise.withResolvers<void>();

	override async update<T>(
		key: string,
		updater: (current: T | null) => T | null,
	): Promise<T | null> {
		this.releaseWrite?.();
		await this.writeGate.promise;
		return super.update(key, updater);
	}

	release(): void {
		this.writeGate.resolve();
	}
}

class AtomicMemoryStorage extends MemoryStorage {
	private atomicUpdateTail: Promise<void> = Promise.resolve();

	async update<T>(
		key: string,
		updater: (current: T | null) => T | null,
	): Promise<T | null> {
		let result: T | null = null;
		const update = this.atomicUpdateTail.then(() => {
			const current = (this.data.get(key) as T | undefined) ?? null;
			result = updater(structuredClone(current));
			if (result === null) {
				this.data.delete(key);
			} else {
				this.data.set(key, structuredClone(result));
			}
		});
		this.atomicUpdateTail = update.catch(() => undefined);
		await update;
		return structuredClone(result);
	}
}

class GatedAtomicMemoryStorage extends MemoryStorage {
	private atomicUpdateTail: Promise<void> = Promise.resolve();
	private gateNextUpdate = false;
	private readonly gate = Promise.withResolvers<void>();
	private readonly started = Promise.withResolvers<void>();

	gateNext(): Promise<void> {
		this.gateNextUpdate = true;
		return this.started.promise;
	}

	release(): void {
		this.gate.resolve();
	}

	override async update<T>(
		key: string,
		updater: (current: T | null) => T | null,
	): Promise<T | null> {
		let result: T | null = null;
		const shouldGate = this.gateNextUpdate;
		this.gateNextUpdate = false;
		const update = this.atomicUpdateTail.then(async () => {
			if (shouldGate) {
				this.started.resolve();
				await this.gate.promise;
			}
			const current = (this.data.get(key) as T | undefined) ?? null;
			result = updater(structuredClone(current));
			if (result === null) this.data.delete(key);
			else this.data.set(key, structuredClone(result));
		});
		this.atomicUpdateTail = update.catch(() => undefined);
		await update;
		return structuredClone(result);
	}
}

function sleep(ms: number): Promise<void> {
	return new Promise((resolve) => setTimeout(resolve, ms));
}

function buildEvent(partial: Partial<SyncEvent> = {}): SyncEvent {
	return {
		id: partial.id ?? `evt_${Math.random().toString(36).slice(2, 8)}`,
		type: partial.type ?? "item_updated",
		entityId: partial.entityId ?? "item_1",
		entityType: partial.entityType ?? "item",
		vaultId: partial.vaultId ?? "vault_1",
		version: partial.version ?? 1,
		clientId: partial.clientId ?? "other_client",
		userId: partial.userId ?? "user_1",
		timestamp: partial.timestamp ?? Date.now(),
		metadata: partial.metadata,
	};
}

function apiResult<T>(data: T) {
	return { data, etag: null, requestId: null };
}

/** The retained outcome an applied Item mutation now answers with. */
function appliedOutcome(
	kind: string,
	itemId: string,
	version: number,
	operationId?: string,
) {
	return apiResult({
		operationId: operationId ?? itemId,
		kind,
		result: { status: "applied" as const, itemId, version },
	});
}

/**
 * The version an applied Item mutation reaches: one past the strong version it was written
 * against. The retained outcome now carries it, where the response ETag used to.
 */
function nextVersion(options?: TestWriteOptions): number {
	const match = /^"(\d+)"$/.exec(options?.etag ?? "");
	return match?.[1] ? Number(match[1]) + 1 : 1;
}

interface TestApiClientOptions {
	changes?: (input: { sinceId?: string; limit?: number }) => Promise<{
		events: SyncEvent[];
		hasMore: boolean;
		requiresFullRefresh: boolean;
		cursor: { id: string } | null;
	}>;
	getItem?: (itemId: string) => Promise<Record<string, unknown>>;
	getOperation?: (operationId: string) => Promise<CreateItemOperationOutcome>;
	events?: (signal?: AbortSignal) => Promise<Response>;
}

function testApiClient(options: TestApiClientOptions = {}): SyncApiClient {
	return {
		sync: {
			events: (signal?: AbortSignal) =>
				options.events?.(signal) ??
				Promise.resolve(
					new Response(
						new ReadableStream({
							start(controller) {
								controller.close();
							},
						}),
						{ status: 200 },
					),
				),
			changes: async (input: { sinceId?: string; limit?: number }) =>
				apiResult(
					await (options.changes?.(input) ??
						Promise.resolve({
							events: [],
							hasMore: false,
							requiresFullRefresh: false,
							cursor: null,
						})),
				),
		},
		items: {
			get: async (itemId: string) =>
				apiResult(
					await (options.getItem?.(itemId) ??
						Promise.resolve(
							serverEncryptedItem({
								id: itemId,
								vaultId: "vault_1",
								category: "login",
								favorite: false,
								encryptedData: "ciphertext",
								encryptionIv: "iv",
								encryptionAlgorithm: "AES-GCM-AAD-V1",
								encryptionVersion: 1,
								encryptedByUserId: "user_1",
								version: 1,
								lastModifiedBy: "user_1",
								createdAt: "2026-03-13T00:00:00.000Z",
								updatedAt: "2026-03-13T00:00:00.000Z",
								deletedAt: null,
								attachments: [],
							}),
						)),
				),
			listInVault: async () => apiResult([]),
		},
		operations: {
			get: async (operationId: string) =>
				apiResult(
					await (options.getOperation?.(operationId) ??
						Promise.reject(new Error("Operation lookup was not expected"))),
				),
		},
		vaults: {
			get: async () =>
				apiResult({
					id: "vault_1",
					name: "Vault",
					vaultType: "personal",
					icon: null,
					imageUrl: null,
				}),
			list: async () => apiResult([]),
		},
	} as unknown as SyncApiClient;
}

interface TestWriteOptions {
	etag?: string;
	idempotencyKey?: string;
}

interface OutboundClientHandlers {
	create?: (
		itemId: string,
		options?: TestWriteOptions,
	) => Promise<"vault_read_only" | "vault_key_superseded" | undefined>;
	update?: (itemId: string, options?: TestWriteOptions) => Promise<void>;
	trash?: (itemId: string, options?: TestWriteOptions) => Promise<void>;
	deletePermanently?: (
		itemId: string,
		options?: TestWriteOptions,
	) => Promise<void>;
	restore?: (itemId: string, options?: TestWriteOptions) => Promise<void>;
	move?: (itemId: string, options?: TestWriteOptions) => Promise<void>;
	setFavorite?: (itemId: string, options?: TestWriteOptions) => Promise<void>;
}

function outboundApiClient(
	handlers: OutboundClientHandlers = {},
): OutboundQueueApiClient {
	return {
		items: {
			create: async (
				_vaultId: string,
				itemId: string,
				_input: unknown,
				options?: TestWriteOptions,
			) => {
				const rejection = await handlers.create?.(itemId, options);
				if (rejection) {
					return apiResult({
						operationId: options?.idempotencyKey ?? itemId,
						kind: "create_item" as const,
						result: { status: "rejected" as const, code: rejection },
					});
				}
				return apiResult({
					operationId: options?.idempotencyKey ?? itemId,
					kind: "create_item" as const,
					result: { status: "applied" as const, itemId, version: 1 },
				});
			},
			update: async (
				itemId: string,
				_input: unknown,
				options?: TestWriteOptions,
			) => {
				await handlers.update?.(itemId, options);
				return appliedOutcome(
					"update_item",
					itemId,
					nextVersion(options),
					options?.idempotencyKey,
				);
			},
			trash: async (itemId: string, options?: TestWriteOptions) => {
				await handlers.trash?.(itemId, options);
				return appliedOutcome(
					"trash_item",
					itemId,
					nextVersion(options),
					options?.idempotencyKey,
				);
			},
			deletePermanently: async (itemId: string, options?: TestWriteOptions) => {
				await handlers.deletePermanently?.(itemId, options);
				return appliedOutcome(
					"permanently_delete_item",
					itemId,
					nextVersion(options),
					options?.idempotencyKey,
				);
			},
			restore: async (itemId: string, options?: TestWriteOptions) => {
				await handlers.restore?.(itemId, options);
				return appliedOutcome(
					"restore_item",
					itemId,
					nextVersion(options),
					options?.idempotencyKey,
				);
			},
			move: async (
				itemId: string,
				_input: unknown,
				options?: TestWriteOptions,
			) => {
				await handlers.move?.(itemId, options);
				return appliedOutcome(
					"move_item",
					itemId,
					nextVersion(options),
					options?.idempotencyKey,
				);
			},
			setFavorite: async (
				itemId: string,
				_input: unknown,
				options?: TestWriteOptions,
			) => {
				await handlers.setFavorite?.(itemId, options);
				return appliedOutcome(
					"set_item_favorite",
					itemId,
					nextVersion(options),
					options?.idempotencyKey,
				);
			},
		},
	} as unknown as OutboundQueueApiClient;
}

/** A catch-up page whose first item is the one that will not decrypt locally. */
function poisonItemClient() {
	return testApiClient({
		changes: async () => ({
			events: [
				buildEvent({ id: "evt_11", entityId: "item_poison" }),
				buildEvent({ id: "evt_12", entityId: "item_ok" }),
			],
			hasMore: false,
			requiresFullRefresh: false,
			cursor: { id: "evt_12" },
		}),
	});
}

describe("sync engine regressions", () => {
	test("initializes a cold source from its committed bootstrap cursor before catch-up", async () => {
		const storage = new MemoryStorage();
		const changesSinceIds: Array<string | undefined> = [];
		let itemReads = 0;
		let initializations = 0;
		const orchestrator = new SyncOrchestrator({
			syncManager: { clientId: "self_client", storage },
			apiClient: testApiClient({
				changes: async ({ sinceId }) => {
					changesSinceIds.push(sinceId);
					return {
						events:
							sinceId === "evt_bootstrap"
								? []
								: [buildEvent({ id: "evt_historical" })],
						hasMore: false,
						requiresFullRefresh: false,
						cursor: sinceId ? { id: sinceId } : { id: "evt_historical" },
					};
				},
				getItem: async () => {
					itemReads += 1;
					return {};
				},
			}),
			itemCache: stubItemCache(),
			itemCacheAccountId: "account_a",
			initializeFromServer: async () => {
				initializations += 1;
				return { id: "evt_bootstrap" };
			},
			outboundQueue: new OutboundQueue(storage, "self_client"),
		});

		await (orchestrator as any).runCatchUp();

		expect(initializations).toBe(1);
		expect(changesSinceIds).toEqual(["evt_bootstrap"]);
		expect(itemReads).toBe(0);
		expect((await storage.get<{ id: string }>("lastSyncCursor"))?.id).toBe(
			"evt_bootstrap",
		);
		orchestrator.dispose();
	});

	test("replaces a stale durable cursor with the cache generation baseline", async () => {
		const storage = new MemoryStorage();
		await storage.set("lastSyncCursor", { id: "evt_stale" });
		await storage.set("syncBaselineV1", {
			initialized: true,
			cursor: { id: "evt_stale" },
		});
		const changesSinceIds: Array<string | undefined> = [];
		const orchestrator = new SyncOrchestrator({
			syncManager: { clientId: "self_client", storage },
			apiClient: testApiClient({
				changes: async ({ sinceId }) => {
					changesSinceIds.push(sinceId);
					return {
						events: [],
						hasMore: false,
						requiresFullRefresh: false,
						cursor: sinceId ? { id: sinceId } : null,
					};
				},
			}),
			itemCache: stubItemCache(),
			itemCacheAccountId: "account_a",
			initializeFromServer: async () => ({ id: "evt_bootstrap" }),
			outboundQueue: new OutboundQueue(storage, "self_client"),
		});

		await (orchestrator as any).runCatchUp();

		expect(changesSinceIds).toEqual(["evt_bootstrap"]);
		expect((await storage.get<{ id: string }>("lastSyncCursor"))?.id).toBe(
			"evt_bootstrap",
		);
		orchestrator.dispose();
	});

	test("remembers a committed bootstrap with no event cursor", async () => {
		const storage = new MemoryStorage();
		let initializations = 0;
		const orchestrator = new SyncOrchestrator({
			syncManager: { clientId: "self_client", storage },
			apiClient: testApiClient(),
			itemCache: stubItemCache(),
			itemCacheAccountId: "account_a",
			initializeFromServer: async () => {
				initializations += 1;
				return null;
			},
			outboundQueue: new OutboundQueue(storage, "self_client"),
		});

		await (orchestrator as any).runCatchUp();
		await (orchestrator as any).runCatchUp();

		expect(initializations).toBe(1);
		orchestrator.disconnect();
		await (orchestrator as any).runCatchUp();
		expect(initializations).toBe(2);
		orchestrator.dispose();
	});

	test("does not record an initial baseline when bootstrap fails", async () => {
		const storage = new MemoryStorage();
		const orchestrator = new SyncOrchestrator({
			syncManager: { clientId: "self_client", storage },
			apiClient: testApiClient(),
			itemCache: stubItemCache(),
			itemCacheAccountId: "account_a",
			initializeFromServer: async () => {
				throw new Error("bootstrap failed");
			},
			outboundQueue: new OutboundQueue(storage, "self_client"),
		});

		await expect((orchestrator as any).runCatchUp()).rejects.toThrow(
			"bootstrap failed",
		);
		expect(await storage.get("syncBaselineV1")).toBeNull();
		expect(await storage.get("lastSyncCursor")).toBeNull();
		orchestrator.dispose();
	});

	test("applies an Item event committed after the bootstrap watermark", async () => {
		const storage = new MemoryStorage();
		const changesSinceIds: Array<string | undefined> = [];
		let itemReads = 0;
		const orchestrator = new SyncOrchestrator({
			syncManager: { clientId: "self_client", storage },
			apiClient: testApiClient({
				changes: async ({ sinceId }) => {
					changesSinceIds.push(sinceId);
					return {
						events: [
							buildEvent({
								id: "evt_concurrent",
								entityId: "item_concurrent",
							}),
						],
						hasMore: false,
						requiresFullRefresh: false,
						cursor: { id: "evt_concurrent" },
					};
				},
				getItem: async () => {
					itemReads += 1;
					return {};
				},
			}),
			itemCache: stubItemCache(),
			itemCacheAccountId: "account_a",
			initializeFromServer: async () => ({ id: "evt_bootstrap" }),
			outboundQueue: new OutboundQueue(storage, "self_client"),
		});

		await (orchestrator as any).runCatchUp();

		expect(changesSinceIds).toEqual(["evt_bootstrap"]);
		expect(itemReads).toBe(1);
		expect((await storage.get<{ id: string }>("lastSyncCursor"))?.id).toBe(
			"evt_concurrent",
		);
		orchestrator.dispose();
	});

	test("does not advance cursor when live delta application fails", async () => {
		const storage = new MemoryStorage();
		await storage.set("lastSyncCursor", { id: "evt_10" });
		const outboundQueue = new OutboundQueue(storage, "self_client");

		const orchestrator = new SyncOrchestrator({
			syncManager: {
				clientId: "self_client",
				storage,
			},
			apiClient: testApiClient({
				getItem: async () => {
					throw new Error("delta failed");
				},
			}),
			itemCache: stubItemCache(),
			outboundQueue,
		});

		// Directly invoke applyEvent to test delta failure behavior
		try {
			await (orchestrator as any).applyEvent(
				buildEvent({
					id: "evt_11",
					clientId: "other_client",
					type: "item_updated",
					entityId: "item_1",
				}),
			);
		} catch {
			// Expected to throw — delta sync fails
		}

		const cursor = await storage.get<{ id: string }>("lastSyncCursor");
		expect(cursor?.id).toBe("evt_10");

		orchestrator.dispose();
	});

	test("advances the cursor only after a staged full refresh succeeds", async () => {
		const storage = new MemoryStorage();
		await storage.set("lastSyncCursor", { id: "evt_5" });
		const outboundQueue = new OutboundQueue(storage, "self_client");
		const refreshAccounts: string[] = [];
		const itemCache = stubItemCache();

		const orchestrator = new SyncOrchestrator({
			syncManager: {
				clientId: "self_client",
				storage,
			},
			apiClient: testApiClient({
				changes: async () => ({
					events: [],
					hasMore: false,
					requiresFullRefresh: true,
					cursor: { id: "evt_20" },
				}),
			}),
			itemCache,
			// Scoped by accountId, never the email: an email is not an identity.
			itemCacheAccountId: "acc_alice",
			itemCacheAccountEmail: "alice@example.com",
			refreshFromServer: async (_client, accountId) => {
				expect((await storage.get<{ id: string }>("lastSyncCursor"))?.id).toBe(
					"evt_5",
				);
				refreshAccounts.push(accountId);
			},
			outboundQueue,
		});

		await (orchestrator as any).runCatchUp();

		const cursor = await storage.get<{ id: string }>("lastSyncCursor");
		expect(cursor?.id).toBe("evt_20");
		expect(refreshAccounts).toEqual(["acc_alice"]);

		orchestrator.dispose();
	});

	test("keeps the previous cursor when a staged full refresh fails", async () => {
		const storage = new MemoryStorage();
		await storage.set("lastSyncCursor", { id: "evt_5" });
		const outboundQueue = new OutboundQueue(storage, "self_client");
		const orchestrator = new SyncOrchestrator({
			syncManager: {
				clientId: "self_client",
				storage,
			},
			apiClient: testApiClient({
				changes: async () => ({
					events: [],
					hasMore: false,
					requiresFullRefresh: true,
					cursor: { id: "evt_20" },
				}),
			}),
			itemCache: stubItemCache(),
			itemCacheAccountId: "acc_alice",
			refreshFromServer: async () => {
				throw new Error("staging failed");
			},
			outboundQueue,
		});

		await expect((orchestrator as any).runCatchUp()).rejects.toThrow(
			"staging failed",
		);
		expect((await storage.get<{ id: string }>("lastSyncCursor"))?.id).toBe(
			"evt_5",
		);

		orchestrator.dispose();
	});

	// An email is not an account identity. Letting one name a cache scope makes
	// `ItemCache` create a collection keyed by an email, and makes
	// `VaultRepository.openAccount` register a replica under one.
	test("never scopes a cache write by an email", async () => {
		const storage = new MemoryStorage();
		const outboundQueue = new OutboundQueue(storage, "self_client");
		const upsertScopes: Array<string | undefined> = [];
		const itemCache = stubItemCache({
			upsertCachedItem: async (_item, accountId?: string) => {
				upsertScopes.push(accountId);
			},
		});

		const orchestrator = new SyncOrchestrator({
			syncManager: {
				clientId: "self_client",
				storage,
			},
			apiClient: testApiClient(),
			itemCache,
			// Only an email is configured — no accountId to scope by.
			itemCacheAccountEmail: "alice@example.com",
			outboundQueue,
		});

		try {
			await (orchestrator as any).applyEvent(
				buildEvent({ id: "evt_1", type: "item_updated", entityId: "item_1" }),
			);
		} catch {
			// Refusing the write outright is the correct outcome.
		}

		expect(upsertScopes).not.toContain("alice@example.com");

		orchestrator.dispose();
	});

	// One item nobody can decrypt used to wedge sync forever: the throw aborted
	// catch-up before the cursor was stored, so every reconnect replayed it.
	test("advances past an item the cache cannot decrypt", async () => {
		const storage = new MemoryStorage();
		await storage.set("lastSyncCursor", { id: "evt_10" });
		const outboundQueue = new OutboundQueue(storage, "self_client");
		const upsertedIds: string[] = [];

		const orchestrator = new SyncOrchestrator({
			syncManager: {
				clientId: "self_client",
				storage,
			},
			apiClient: poisonItemClient(),
			// `VaultRepository.upsertEncrypted` swallows a decryption failure and still
			// caches the ciphertext, so the sync layer sees a plain successful write.
			itemCache: stubItemCache({
				upsertCachedItem: async (item) => {
					upsertedIds.push(item.id);
				},
			}),
			itemCacheAccountId: "acc_alice",
			outboundQueue,
		});

		await (orchestrator as any).runCatchUp();

		expect(upsertedIds).toEqual(["item_poison", "item_ok"]);
		expect((await storage.get<{ id: string }>("lastSyncCursor"))?.id).toBe(
			"evt_12",
		);

		orchestrator.dispose();
	});

	// Guards the placement of the fix above: tolerating the failure anywhere in the
	// sync layer would also skip events that failed for transient reasons.
	test("keeps the cursor when an item cache write throws", async () => {
		const storage = new MemoryStorage();
		await storage.set("lastSyncCursor", { id: "evt_10" });
		const outboundQueue = new OutboundQueue(storage, "self_client");

		const orchestrator = new SyncOrchestrator({
			syncManager: {
				clientId: "self_client",
				storage,
			},
			apiClient: poisonItemClient(),
			itemCache: stubItemCache({
				upsertCachedItem: async () => {
					throw new Error("cache write failed");
				},
			}),
			itemCacheAccountId: "acc_alice",
			outboundQueue,
		});

		await expect((orchestrator as any).runCatchUp()).rejects.toThrow(
			"cache write failed",
		);

		expect((await storage.get<{ id: string }>("lastSyncCursor"))?.id).toBe(
			"evt_10",
		);

		orchestrator.dispose();
	});

	test("applies and acknowledges an own event even while its command is pending", async () => {
		const storage = new MemoryStorage();
		const outboundQueue = new OutboundQueue(storage, "self_client");
		await outboundQueue.enqueue(
			buildDeleteMutation("account_a", "item_1", {
				type: "toggle_favorite",
				favorite: true,
			}),
		);
		const upsertedVersions: number[] = [];
		const orchestrator = new SyncOrchestrator({
			syncManager: { clientId: "self_client", storage },
			apiClient: testApiClient({
				getItem: async (id) =>
					serverEncryptedItem({
						id,
						vaultId: "vault_1",
						category: "login",
						favorite: true,
						encryptedData: "ciphertext",
						encryptionIv: "iv",
						encryptionAlgorithm: "AES-GCM-AAD-V1",
						encryptionVersion: 1,
						encryptedByUserId: "user_1",
						version: 2,
						lastModifiedBy: "user_1",
						createdAt: "2026-03-13T00:00:00.000Z",
						updatedAt: "2026-03-13T00:00:00.000Z",
						deletedAt: null,
						attachments: [],
					}),
			}),
			itemCache: stubItemCache({
				upsertCachedItem: async (item) => {
					upsertedVersions.push(item.version);
				},
			}),
			itemCacheAccountId: "account_a",
			outboundQueue,
		});
		const event = buildEvent({
			id: "evt_own",
			clientId: "self_client",
			entityId: "item_1",
			version: 2,
		});

		await (orchestrator as any).applyEvent(event);

		expect(upsertedVersions).toEqual([2]);
		expect((await storage.get<{ id: string }>("lastSyncCursor"))?.id).toBe(
			"evt_own",
		);
		orchestrator.dispose();
	});

	test("reconciles a retained Operation rejection before advancing its event cursor", async () => {
		const storage = new MemoryStorage();
		const rejected: string[] = [];
		const outboundQueue = new OutboundQueue(storage, "self_client", {
			apply: async () => undefined,
			acknowledge: async () => undefined,
			reject: async (_command, code) => {
				rejected.push(code);
			},
		});
		await outboundQueue.enqueue({
			accountId: "account_a",
			id: "operation_rejected",
			operationId: "operation_rejected",
			type: "create",
			entityId: "item_rejected",
			vaultId: "vault_1",
			category: "login",
			encryptedPayload: {
				vaultKeyVersion: 1,
				encryptedData: "ciphertext",
				encryptionIv: "iv",
				encryptionAlgorithm: "AES-GCM-AAD-V1",
				encryptionVersion: 1,
				encryptedByUserId: "user_1",
			},
			baseVersion: 0,
			timestamp: 1,
			retryCount: 0,
		});
		const orchestrator = new SyncOrchestrator({
			syncManager: { clientId: "self_client", storage },
			apiClient: testApiClient({
				getOperation: async (operationId) => ({
					operationId,
					kind: "create_item",
					result: { status: "rejected", code: "vault_read_only" },
				}),
			}),
			itemCache: stubItemCache(),
			itemCacheAccountId: "account_a",
			outboundQueue,
		});

		await (orchestrator as any).applyEvent(
			buildEvent({
				id: "evt_operation_rejected",
				type: "operation_resolved",
				entityId: "operation_rejected",
				entityType: "operation",
				vaultId: null,
			}),
		);

		expect(rejected).toEqual(["vault_read_only"]);
		expect(outboundQueue.getCommands("account_a")[0]?.status).toBe("failed");
		expect((await storage.get<{ id: string }>("lastSyncCursor"))?.id).toBe(
			"evt_operation_rejected",
		);
		orchestrator.dispose();
	});

	test("keeps the cursor when authoritative Operation lookup fails", async () => {
		const storage = new MemoryStorage();
		await storage.set("lastSyncCursor", { id: "evt_before_operation" });
		const orchestrator = new SyncOrchestrator({
			syncManager: { clientId: "self_client", storage },
			apiClient: testApiClient({
				getOperation: async () => {
					throw new Error("outcome lookup failed");
				},
			}),
			itemCache: stubItemCache(),
			itemCacheAccountId: "account_a",
			outboundQueue: new OutboundQueue(storage, "self_client"),
		});

		await expect(
			(orchestrator as any).applyEvent(
				buildEvent({
					id: "evt_operation",
					type: "operation_resolved",
					entityId: "operation_1",
					entityType: "operation",
					vaultId: null,
				}),
			),
		).rejects.toThrow("outcome lookup failed");
		expect((await storage.get<{ id: string }>("lastSyncCursor"))?.id).toBe(
			"evt_before_operation",
		);
		orchestrator.dispose();
	});

	test("does not discard earlier events for the same Item before advancing", async () => {
		const storage = new MemoryStorage();
		const processed: string[] = [];
		const orchestrator = new SyncOrchestrator({
			syncManager: { clientId: "self_client", storage },
			apiClient: testApiClient({
				changes: async () => ({
					events: [
						buildEvent({ id: "evt_1", entityId: "item_1" }),
						buildEvent({ id: "evt_2", entityId: "item_1" }),
					],
					hasMore: false,
					requiresFullRefresh: false,
					cursor: { id: "evt_2" },
				}),
			}),
			itemCache: stubItemCache(),
			itemCacheAccountId: "account_a",
			outboundQueue: new OutboundQueue(storage, "self_client"),
			onEventProcessed: async (event) => {
				processed.push(event.id);
			},
		});

		await (orchestrator as any).runCatchUp();

		expect(processed).toEqual(["evt_1", "evt_2"]);
		expect((await storage.get<{ id: string }>("lastSyncCursor"))?.id).toBe(
			"evt_2",
		);
		orchestrator.dispose();
	});

	test("coalesces a ping during catch-up into a follow-up pass", async () => {
		const storage = new MemoryStorage();
		const outboundQueue = new OutboundQueue(storage, "self_client");
		const firstPage = Promise.withResolvers<void>();
		let changesCalls = 0;
		const orchestrator = new SyncOrchestrator({
			syncManager: { clientId: "self_client", storage },
			apiClient: testApiClient({
				changes: async () => {
					changesCalls += 1;
					if (changesCalls === 1) await firstPage.promise;
					return {
						events: [],
						hasMore: false,
						requiresFullRefresh: false,
						cursor: { id: `evt_${changesCalls}` },
					};
				},
			}),
			itemCache: stubItemCache(),
			itemCacheAccountId: "account_a",
			outboundQueue,
		});

		const catchUp = (orchestrator as any).runCatchUp();
		await Promise.resolve();
		await (orchestrator as any).runCatchUp();
		firstPage.resolve();
		await catchUp;

		expect(changesCalls).toBe(2);
		expect((await storage.get<{ id: string }>("lastSyncCursor"))?.id).toBe(
			"evt_2",
		);
		orchestrator.dispose();
	});

	test("calls onSyncPing when receiving sync ping event", async () => {
		const storage = new MemoryStorage();
		let pingCount = 0;

		const manager = createSyncManager({
			clientId: "self_client",
			openSyncEvents: async () => new Response(),
			storage,
			onSyncPing: () => {
				pingCount++;
			},
		});

		(manager as any).processEvent(
			`event: sync\ndata: ${JSON.stringify({ timestamp: Date.now() })}\n\n`,
		);
		(manager as any).processEvent(
			`event: sync\ndata: ${JSON.stringify({ timestamp: Date.now() })}\n\n`,
		);

		expect(pingCount).toBe(2);
		expect(manager.getLastEventCursor()).toBeNull();
		manager.disconnect();
	});

	test("opens SSE through the supplied account transport", async () => {
		const storage = new MemoryStorage();
		let receivedSignal: AbortSignal | undefined;
		const manager = createSyncManager({
			clientId: "self_client",
			storage,
			openSyncEvents: async (signal) => {
				receivedSignal = signal;
				return new Response(
					new ReadableStream({
						start(controller) {
							controller.close();
						},
					}),
					{ status: 200 },
				);
			},
		});

		await manager.connect();
		expect(receivedSignal).toBeInstanceOf(AbortSignal);
		manager.disconnect();
	});

	test("routes session_revoked events to onSessionRevoked only", async () => {
		const storage = new MemoryStorage();
		const revokedPayloads: Array<{
			type: string;
			userId: string;
			sessionId: string;
			timestamp: number;
			reason?: string;
		}> = [];

		const manager = createSyncManager({
			clientId: "self_client",
			openSyncEvents: async () => new Response(),
			storage,
			onSessionRevoked: (payload) => {
				revokedPayloads.push(payload);
			},
		});

		// New format: event: session_revoked with session_id (snake_case)
		(manager as any).processEvent(
			`event: session_revoked\ndata: ${JSON.stringify({
				session_id: "session_1",
				reason: "device_revoked",
				timestamp: 123456,
			})}\n\n`,
		);

		expect(revokedPayloads).toEqual([
			{
				type: "session_revoked",
				userId: "",
				sessionId: "session_1",
				timestamp: 123456,
				reason: "device_revoked",
			},
		]);
		expect(manager.getLastEventCursor()).toBeNull();
		manager.disconnect();
	});

	test("keeps update after delete+restore during queue compaction", async () => {
		const storage = new MemoryStorage();
		const queue = new OutboundQueue(storage, "self_client");

		queue.enqueue({
			id: "m_delete",
			type: "delete",
			entityId: "item_1",
			vaultId: "vault_1",
			baseVersion: 1,
			accountEmail: "alice@example.com",
			accountId: "account-alice",
			timestamp: 1,
			retryCount: 0,
		});
		queue.enqueue({
			id: "m_restore",
			type: "restore",
			entityId: "item_1",
			vaultId: "vault_1",
			baseVersion: 2,
			accountEmail: "alice@example.com",
			accountId: "account-alice",
			timestamp: 2,
			retryCount: 0,
		});
		queue.enqueue({
			id: "m_update",
			type: "update",
			entityId: "item_1",
			vaultId: "vault_1",
			encryptedPayload: {
				vaultKeyVersion: 1,
				encryptedData: "cipher",
				encryptionIv: "iv",
				encryptionAlgorithm: "AES-GCM-AAD-V1",
				encryptionVersion: 1,
				encryptedByUserId: "user_1",
			},
			baseVersion: 3,
			accountEmail: "alice@example.com",
			accountId: "account-alice",
			timestamp: 3,
			retryCount: 0,
		});

		const operations: string[] = [];
		queue.compact();
		await queue.drain(() =>
			outboundApiClient({
				update: async () => {
					operations.push("update");
				},
				trash: async () => {
					operations.push("delete");
				},
				deletePermanently: async () => {
					operations.push("permanent_delete");
				},
				restore: async () => {
					operations.push("restore");
				},
				move: async () => {
					operations.push("move");
				},
				setFavorite: async () => {
					operations.push("toggle_favorite");
				},
			}),
		);

		expect(operations).toEqual(["delete", "restore", "update"]);
		expect(queue.getPendingCount()).toBe(0);
	});

	test("isolates outbound queues for emails that previously collided", async () => {
		const storage = new MemoryStorage();
		const queue = new OutboundQueue(storage, "self_client");
		const firstEmail = "a+b@example.com";
		const secondEmail = "a.b@example.com";

		queue.enqueue({
			id: "m1",
			type: "delete",
			entityId: "item_1",
			vaultId: "vault_1",
			baseVersion: 1,
			accountEmail: firstEmail,
			accountId: "account-first",
			timestamp: 1,
			retryCount: 0,
		});
		queue.enqueue({
			id: "m2",
			type: "delete",
			entityId: "item_2",
			vaultId: "vault_1",
			baseVersion: 1,
			accountEmail: secondEmail,
			accountId: "account-second",
			timestamp: 2,
			retryCount: 0,
		});

		await sleep(0);

		const restored = new OutboundQueue(storage, "self_client");
		await restored.restore();

		const perAccountItemIds = new Map<string, string[]>();
		await restored.drain((accountId) => {
			perAccountItemIds.set(accountId, []);
			const recordItem = async (itemId: string) => {
				perAccountItemIds.get(accountId)?.push(itemId);
			};
			return outboundApiClient({
				update: recordItem,
				trash: recordItem,
				deletePermanently: recordItem,
				restore: recordItem,
				move: recordItem,
				setFavorite: recordItem,
			});
		});

		expect(perAccountItemIds.get("account-first")).toEqual(["item_1"]);
		expect(perAccountItemIds.get("account-second")).toEqual(["item_2"]);
	});
});

function buildDeleteMutation(
	accountId: string,
	entityId: string,
	overrides: Partial<PendingMutation> = {},
): PendingMutation {
	return {
		accountId,
		id: `m_${accountId}_${entityId}`,
		type: "delete",
		entityId,
		vaultId: "vault_1",
		baseVersion: 1,
		timestamp: 1,
		retryCount: 0,
		...overrides,
	};
}

function networkError(): Error {
	const error = new Error("network down") as Error & { status: number };
	error.status = 503;
	return error;
}

function conflictError(status: 409 | 412): ApiError {
	return new ApiError(
		{
			type: "https://bittery.com/problems/conflict",
			title: "Conflict",
			status,
			code: status === 409 ? "CONFLICT" : "PRECONDITION_FAILED",
		},
		null,
	);
}

describe("outbound queue multi-account drain isolation", () => {
	test("a conflicted encrypted command does not block later Item commands", async () => {
		const queue = new OutboundQueue(new MemoryStorage(), "self_client");
		const encryptedPayload = {
			encryptedData: "local_cipher",
			encryptionIv: "local_iv",
			encryptionAlgorithm: "AES-GCM-AAD-V1",
			encryptionVersion: 1,
			encryptedByUserId: "user_1",
			vaultKeyVersion: 1,
		};
		await queue.enqueue(
			buildDeleteMutation("account_a", "item_a", {
				id: "conflicting-edit",
				type: "update",
				encryptedPayload,
			}),
		);
		await queue.enqueue(
			buildDeleteMutation("account_a", "item_a", {
				id: "later-favorite",
				type: "toggle_favorite",
				favorite: true,
				timestamp: 2,
			}),
		);
		await queue.enqueue(
			buildDeleteMutation("account_a", "item_a", {
				id: "later-edit",
				type: "update",
				encryptedPayload,
				// Written against the version the favorite before it reaches, the way a real
				// client chains: the retained outcome now reports that version, so a command
				// still sitting on the stale one would rightly be refused.
				baseVersion: 2,
				timestamp: 3,
			}),
		);

		const operations: string[] = [];
		let updateAttempts = 0;
		const client = outboundApiClient({
			update: async () => {
				updateAttempts += 1;
				operations.push(`update-${updateAttempts}`);
				if (updateAttempts === 1) throw conflictError(412);
			},
			setFavorite: async () => {
				operations.push("favorite");
			},
		}) as any;
		client.items.get = async (itemId: string) =>
			apiResult(
				serverEncryptedItem({
					id: itemId,
					vaultId: "vault_1",
					category: "login",
					favorite: false,
					encryptedData: "server_cipher",
					encryptionIv: "server_iv",
					encryptionAlgorithm: "AES-GCM-AAD-V1",
					encryptionVersion: 1,
					encryptedByUserId: "user_1",
					version: 2,
					lastModifiedBy: "other_user",
					createdAt: "2026-08-01T00:00:00.000Z",
					updatedAt: "2026-08-02T00:00:00.000Z",
					deletedAt: null,
					attachments: [],
				}),
			);

		await queue.drain(() => client);

		expect(operations).toEqual(["update-1", "favorite", "update-2"]);
		expect(queue.getCommands("account_a")).toMatchObject([
			{ id: "conflicting-edit", status: "conflicted" },
		]);
	});

	test("client creation failure schedules the first runnable command after terminal history", async () => {
		const storage = new AtomicMemoryStorage();
		await storage.set("bittery_pending_mutation_queues_v3", {
			account_a: [
				buildDeleteMutation("account_a", "item_a", {
					id: "conflicted-history",
					status: "conflicted",
					lastError: "content conflict",
				}),
				buildDeleteMutation("account_a", "item_b", {
					id: "failed-history",
					status: "failed",
					lastError: "retry limit reached",
					timestamp: 2,
				}),
				buildDeleteMutation("account_a", "item_b", {
					id: "runnable-command",
					timestamp: 3,
				}),
			],
		});
		const queue = new OutboundQueue(storage, "self_client");
		await queue.restore();

		await queue.drain(async () => {
			throw new Error("client unavailable");
		});

		expect(queue.getCommands("account_a")).toMatchObject([
			{
				id: "conflicted-history",
				status: "conflicted",
				lastError: "content conflict",
				retryCount: 0,
			},
			{
				id: "failed-history",
				status: "failed",
				lastError: "retry limit reached",
				retryCount: 0,
			},
			{
				id: "runnable-command",
				status: "retrying",
				lastError: "client unavailable",
				retryCount: 1,
			},
		]);
	});

	test("restores a durable command from the queue document", async () => {
		const storage = new AtomicMemoryStorage();
		const writer = new OutboundQueue(storage, "tab_a");

		await writer.enqueue(buildDeleteMutation("account_a", "item_a"));

		const restarted = new OutboundQueue(storage, "tab_b");
		await restarted.restore();
		expect(restarted.getCommands("account_a")).toHaveLength(1);
		expect(restarted.getPendingForItem("item_a")?.status).toBe("pending");
	});

	test("removes the queue document after acknowledging its last account command", async () => {
		const storage = new MemoryStorage();
		const queue = new OutboundQueue(storage, "self_client");
		await queue.enqueue(buildDeleteMutation("account_a", "item_a"));

		await queue.drain(() => outboundApiClient());

		expect(await storage.get("bittery_pending_mutation_queues_v3")).toBeNull();
	});

	test("resumes a durable cross-account move through the semantic executor", async () => {
		const storage = new AtomicMemoryStorage();
		const writer = new OutboundQueue(storage, "tab_a");
		await writer.enqueue(
			buildDeleteMutation("account_a", "item_a", {
				id: "transfer_a",
				operationId: "transfer_a",
				type: "cross_account_move",
				targetAccountId: "account_b",
				targetVaultId: "vault_b",
				targetItemId: "item_b",
				category: "login",
				encryptedPayload: {
					vaultKeyVersion: 1,
					encryptedData: "target_ciphertext",
					encryptionIv: "target_iv",
					encryptionAlgorithm: "AES-GCM-AAD-V1",
					encryptionVersion: 1,
					encryptedByUserId: "user_1",
				},
			}),
		);

		const executed: string[] = [];
		const restarted = new OutboundQueue(storage, "tab_b", {
			apply: async () => undefined,
			executeSemanticCommand: async (command) => {
				executed.push(command.operationId ?? command.id);
				return { entityId: command.entityId, etag: '"3"', version: 3 };
			},
			acknowledge: async () => undefined,
		});
		await restarted.restore();
		await restarted.drain(() => outboundApiClient());

		expect(executed).toEqual(["transfer_a"]);
		expect(restarted.getPendingCount()).toBe(0);
	});

	test("retains the complete stopped cross-account DTO after semantic rejection", async () => {
		const storage = new MemoryStorage();
		const projected: PendingMutation[] = [];
		const executed: PendingMutation[] = [];
		const rejected: PendingMutation[] = [];
		const rejectionCodes: string[] = [];
		const queue = new OutboundQueue(storage, "self_client", {
			apply: async (command) => {
				projected.push(structuredClone(command));
			},
			executeSemanticCommand: async (command) => {
				executed.push(structuredClone(command));
				throw new SemanticOperationRejected("vault_read_only");
			},
			reject: async (command, code) => {
				rejected.push(structuredClone(command));
				rejectionCodes.push(code);
			},
			acknowledge: async () => undefined,
		});
		const source: PendingMutation = {
			accountId: "account_a",
			accountEmail: "source@example.test",
			id: "source-command-id",
			operationId: "semantic-move-id",
			attemptId: "captured-queue-attempt-id",
			type: "cross_account_move",
			entityId: "source-item-id",
			vaultId: "source-vault-id",
			targetAccountId: "account_b",
			targetVaultId: "target-vault-id",
			targetItemId: "target-item-id",
			category: "login",
			encryptedPayload: {
				vaultKeyVersion: 1,
				encryptedData: "original-target-ciphertext",
				encryptionIv: "original-target-iv",
				encryptionAlgorithm: "AES-GCM-AAD-V1",
				encryptionVersion: 1,
				encryptedByUserId: "target-user-id",
			},
			baseVersion: 6,
			timestamp: 1_700_000_003_000,
			retryCount: 3,
			status: "retrying",
			lastError: "captured transport failure",
			nextAttemptAt: 0,
			conflictCopyId: "captured-conflict-copy-id",
			projectionClaimId: "captured-projection-claim",
			projectionClaimExpiresAt: 1_700_000_004_000,
		};

		await queue.enqueue(source);
		await queue.drain(() => outboundApiClient());
		await queue.drain(() => outboundApiClient());

		// These are the production reconciler callbacks: the test observes the exact
		// command that reaches the projection and semantic-executor boundary, without
		// pretending the Sync package owns a Core cache implementation.
		expect(projected).toEqual([{ ...source, status: "applying" }]);
		expect(executed).toEqual([
			{ ...source, status: "pending", lastError: undefined },
		]);

		const stopped = queue.getCommands("account_a")[0];
		if (!stopped)
			throw new Error("Semantic rejection removed the source command");
		expect(stopped).toEqual({
			...source,
			status: "failed",
			lastError: "Create Item Operation was rejected: vault_read_only",
			nextAttemptAt: undefined,
		});
		expect(rejected).toEqual([stopped]);
		expect(rejectionCodes).toEqual(["vault_read_only"]);
		expect(
			await storage.get<Record<string, PendingMutation[]>>(
				"bittery_pending_mutation_queues_v3",
			),
		).toEqual({ account_a: [stopped] });

		const reopened = new OutboundQueue(storage, "fresh_client");
		await reopened.restore();
		expect(reopened.getCommands("account_a")).toEqual([stopped]);
	});

	test("enqueue resolves only after the command is durably persisted", async () => {
		const storage = new GatedStorage();
		const queue = new OutboundQueue(storage, "self_client");
		let resolved = false;
		const enqueue = queue
			.enqueue(buildDeleteMutation("account_a", "item_a"))
			.then(() => {
				resolved = true;
			});

		await storage.writeStarted;
		expect(resolved).toBe(false);
		storage.release();
		await enqueue;

		const restored = new OutboundQueue(storage, "self_client");
		await restored.restore();
		expect(restored.hasPendingForItem("item_a")).toBe(true);
	});

	test("marks a cloned durable applying snapshot pending after projection", async () => {
		const storage = new AtomicMemoryStorage();
		const queue = new OutboundQueue(storage, "self_client", {
			apply: async () => undefined,
			acknowledge: async () => undefined,
		});

		await queue.enqueue(buildDeleteMutation("account_a", "item_a"));

		expect(queue.getPendingForItem("item_a")?.status).toBe("pending");
		const restarted = new OutboundQueue(storage, "other_client");
		await restarted.restore();
		expect(restarted.getPendingForItem("item_a")?.status).toBe("pending");
	});

	test("does not drain a command before its optimistic projection finishes", async () => {
		const projection = Promise.withResolvers<void>();
		const storage = new MemoryStorage();
		const queue = new OutboundQueue(storage, "self_client");
		let requests = 0;
		const enqueue = queue.enqueue(
			buildDeleteMutation("account_a", "item_a"),
			async () => projection.promise,
		);
		await queue.whenPersisted();

		await queue.drain(() =>
			outboundApiClient({
				trash: async () => {
					requests += 1;
				},
			}),
		);
		expect(requests).toBe(0);

		projection.resolve();
		await enqueue;
		await queue.drain(() =>
			outboundApiClient({
				trash: async () => {
					requests += 1;
				},
			}),
		);
		expect(requests).toBe(1);
	});

	test("replays a crashed applying command before making it drainable", async () => {
		const storage = new MemoryStorage();
		await storage.set("bittery_pending_mutation_queues_v3", {
			account_a: [
				{
					...buildDeleteMutation("account_a", "item_a"),
					status: "applying",
				},
			],
		});
		const applied: string[] = [];
		const queue = new OutboundQueue(storage, "self_client", {
			apply: async (command) => {
				applied.push(command.entityId);
			},
			acknowledge: async () => undefined,
		});

		await queue.restore();

		expect(applied).toEqual(["item_a"]);
		expect(queue.getCommands("account_a")[0]?.status).toBe("pending");
	});

	test("keeps a staged worker command durable and undrainable across worker restart until popup activation", async () => {
		const storage = new AtomicMemoryStorage();
		let projected = 0;
		const writer = new OutboundQueue(storage, "worker", {
			apply: async () => {
				projected += 1;
			},
			acknowledge: async () => undefined,
		});
		await writer.stage(buildDeleteMutation("account_a", "item_a"));
		const queue = new OutboundQueue(storage, "restarted-worker", {
			apply: async () => {
				projected += 1;
			},
			acknowledge: async () => undefined,
		});
		await queue.restore();
		expect(await queue.claimStaged("popup-a", 30_000)).toHaveLength(1);
		let requests = 0;
		await queue.drain(() => {
			requests += 1;
			return outboundApiClient();
		});

		expect(projected).toBe(0);
		expect(requests).toBe(0);
		expect(queue.getPendingForItem("item_a")?.status).toBe("staged");

		await queue.activate("account_a", "m_account_a_item_a", "popup-a");

		expect(projected).toBe(1);
		expect(queue.getPendingForItem("item_a")?.status).toBe("pending");
	});

	test("cancels a rejected staged projection durably without an HTTP write", async () => {
		const storage = new AtomicMemoryStorage();
		const queue = new OutboundQueue(storage, "worker");
		await queue.stage(buildDeleteMutation("account_a", "item_a"));
		expect(await queue.claimStaged("popup-a", 30_000)).toHaveLength(1);
		await queue.cancel("account_a", "m_account_a_item_a", "popup-a");
		let requests = 0;
		await queue.drain(() => {
			requests += 1;
			return outboundApiClient();
		});
		const restarted = new OutboundQueue(storage, "restarted-worker");
		await restarted.restore();

		expect(requests).toBe(0);
		expect(restarted.getPendingCount()).toBe(0);
	});

	test("a staged command blocks later active commands for the same Item", async () => {
		const queue = new OutboundQueue(new MemoryStorage(), "worker");
		await queue.stage(buildDeleteMutation("account_a", "item_a"));
		await queue.enqueue(
			buildDeleteMutation("account_a", "item_a", {
				id: "later-command",
				timestamp: 2,
			}),
		);
		expect(await queue.claimStaged("popup-a", 30_000)).toHaveLength(1);
		expect(await queue.claimStaged("popup-b", 30_000)).toHaveLength(0);
		let requests = 0;
		const client = outboundApiClient({
			trash: async () => {
				requests += 1;
			},
		});

		await queue.drain(() => client);
		expect(requests).toBe(0);

		await queue.activate("account_a", "m_account_a_item_a", "popup-a");
		await queue.drain(() => client);
		expect(requests).toBe(2);
	});

	test("an expired popup claim can be recovered without duplicate projection", async () => {
		let now = 1_000;
		const queue = new OutboundQueue(
			new MemoryStorage(),
			"worker",
			undefined,
			() => now,
		);
		await queue.stage(buildDeleteMutation("account_a", "item_a"));

		expect(await queue.claimStaged("popup-a", 100)).toHaveLength(1);
		expect(await queue.claimStaged("popup-b", 100)).toHaveLength(0);
		now = 1_101;
		expect(await queue.claimStaged("popup-b", 100)).toHaveLength(1);
		expect(
			await queue.activate("account_a", "m_account_a_item_a", "popup-a"),
		).toBe(false);
		expect(
			await queue.activate("account_a", "m_account_a_item_a", "popup-b"),
		).toBe(true);
	});

	test("does not grant a second initial enqueue ownership of an existing operation", async () => {
		const queue = new OutboundQueue(new MemoryStorage(), "worker");
		const command = buildDeleteMutation("account_a", "item_a");

		expect(
			await queue.stage(command, { id: "popup-a", expiresAt: 30_000 }),
		).toBe(true);
		expect(
			await queue.stage(command, { id: "popup-b", expiresAt: 30_000 }),
		).toBe(false);
		expect(queue.getPendingForItem("item_a")?.projectionClaimId).toBe(
			"popup-a",
		);
	});

	test("merges concurrent tab writes and acknowledgements without losing commands", async () => {
		const storage = new AtomicMemoryStorage();
		const firstTab = new OutboundQueue(storage, "tab_a");
		const secondTab = new OutboundQueue(storage, "tab_b");
		await Promise.all([
			firstTab.enqueue(buildDeleteMutation("account_a", "item_a")),
			secondTab.enqueue(buildDeleteMutation("account_a", "item_b")),
		]);
		const request = Promise.withResolvers<void>();
		const requested = Promise.withResolvers<void>();
		const sent: string[] = [];
		const drain = firstTab.drain(() =>
			outboundApiClient({
				trash: async (itemId) => {
					sent.push(itemId);
					requested.resolve();
					await request.promise;
				},
			}),
		);
		await requested.promise;
		await secondTab.enqueue(
			buildDeleteMutation("account_a", "item_c", { timestamp: 2 }),
		);
		request.resolve();
		await drain;

		const restarted = new OutboundQueue(storage, "tab_c");
		await restarted.restore();
		const durable = restarted
			.getCommands("account_a")
			.map((command) => command.entityId);
		expect([...sent, ...durable].sort()).toEqual([
			"item_a",
			"item_b",
			"item_c",
		]);
		expect(new Set([...sent, ...durable]).size).toBe(3);
	});

	test("does not resurrect an acknowledged command from a stale tab snapshot", async () => {
		const storage = new AtomicMemoryStorage();
		const seed = new OutboundQueue(storage, "seed");
		await seed.enqueue(buildDeleteMutation("account_a", "acknowledged_item"));

		const drainingTab = new OutboundQueue(storage, "tab_a");
		const discarded: string[] = [];
		const staleTab = new OutboundQueue(storage, "tab_b", {
			apply: async () => undefined,
			discardAcknowledgedElsewhere: async (command) => {
				discarded.push(command.entityId);
			},
			acknowledge: async () => undefined,
		});
		await Promise.all([drainingTab.restore(), staleTab.restore()]);

		await drainingTab.drain(() => outboundApiClient());
		await staleTab.enqueue(
			buildDeleteMutation("account_a", "new_item", {
				id: "new-operation",
				operationId: "new-operation",
				timestamp: 2,
			}),
		);

		const restarted = new OutboundQueue(storage, "tab_c");
		await restarted.restore();

		expect(
			restarted.getCommands("account_a").map((command) => command.entityId),
		).toEqual(["new_item"]);
		expect(discarded).toEqual(["acknowledged_item"]);
	});

	test("does not overwrite another tab's newer retry attempt with a stale snapshot", async () => {
		const storage = new AtomicMemoryStorage();
		const writer = new OutboundQueue(storage, "tab_a");
		await writer.enqueue(buildDeleteMutation("account_a", "shared_item"));
		const staleTab = new OutboundQueue(storage, "tab_b");
		await staleTab.restore();

		await storage.update<Record<string, PendingMutation[]>>(
			"bittery_pending_mutation_queues_v3",
			(current) => {
				const command = current?.account_a?.[0];
				if (!current || !command) throw new Error("missing durable command");
				command.baseVersion = 2;
				command.attemptId = "newer-attempt";
				command.retryCount = 1;
				command.status = "retrying";
				return current;
			},
		);
		await staleTab.enqueue(
			buildDeleteMutation("account_a", "new_item", {
				id: "new-operation",
				operationId: "new-operation",
				timestamp: 2,
			}),
		);

		const restarted = new OutboundQueue(storage, "tab_c");
		await restarted.restore();
		const shared = restarted.getPendingForItem("shared_item");
		expect(shared?.baseVersion).toBe(2);
		expect(shared?.attemptId).toBe("newer-attempt");
		expect(shared?.status).toBe("retrying");
	});

	test("compaction preserves semantic command order", async () => {
		const queue = new OutboundQueue(new MemoryStorage(), "self_client");
		const commands: PendingMutation[] = [
			buildDeleteMutation("account_a", "item_a", {
				id: "edit_1",
				type: "update",
				encryptedPayload: {
					vaultKeyVersion: 1,
					encryptedData: "cipher_1",
					encryptionIv: "iv_1",
					encryptionAlgorithm: "AES-GCM-AAD-V1",
					encryptionVersion: 1,
					encryptedByUserId: "user_1",
				},
			}),
			buildDeleteMutation("account_a", "item_a", {
				id: "trash",
				type: "delete",
				timestamp: 2,
			}),
			buildDeleteMutation("account_a", "item_a", {
				id: "forever",
				type: "permanent_delete",
				timestamp: 3,
			}),
			buildDeleteMutation("account_a", "item_b", {
				id: "trash_b",
				type: "delete",
				timestamp: 4,
			}),
			buildDeleteMutation("account_a", "item_b", {
				id: "restore_b",
				type: "restore",
				timestamp: 5,
			}),
		];
		for (const command of commands) await queue.enqueue(command);
		queue.compact();

		const sent: string[] = [];
		await queue.drain(() =>
			outboundApiClient({
				update: async () => {
					sent.push("edit_1");
				},
				trash: async (itemId) => {
					sent.push(`trash:${itemId}`);
				},
				deletePermanently: async () => {
					sent.push("forever");
				},
				restore: async () => {
					sent.push("restore_b");
				},
			}),
		);

		expect(sent).toEqual([
			"edit_1",
			"trash:item_a",
			"forever",
			"trash:item_b",
			"restore_b",
		]);
	});

	test("compaction retains repeated encrypted edits and moves", async () => {
		const queue = new OutboundQueue(new MemoryStorage(), "self_client");
		for (const [index, type] of [
			"update",
			"update",
			"move",
			"move",
		].entries()) {
			await queue.enqueue(
				buildDeleteMutation("account_a", "item_a", {
					id: `${type}_${index}`,
					type: type as "update" | "move",
					targetVaultId: type === "move" ? `vault_${index}` : undefined,
					encryptedPayload: {
						vaultKeyVersion: 1,
						encryptedData: `cipher_${index}`,
						encryptionIv: `iv_${index}`,
						encryptionAlgorithm: "AES-GCM-AAD-V1",
						encryptionVersion: 1,
						encryptedByUserId: "user_1",
					},
					baseVersion: index + 1,
					timestamp: index,
				}),
			);
		}
		queue.compact();
		const sent: string[] = [];

		await queue.drain(() =>
			outboundApiClient({
				update: async () => {
					sent.push("update");
				},
				move: async () => {
					sent.push("move");
				},
			}),
		);

		expect(sent).toEqual(["update", "update", "move", "move"]);
	});

	test("adopts an acknowledgement ETag for the next Item command", async () => {
		const queue = new OutboundQueue(new MemoryStorage(), "self_client");
		await queue.enqueue(
			buildDeleteMutation("account_a", "item_a", { id: "trash" }),
		);
		await queue.enqueue(
			buildDeleteMutation("account_a", "item_a", {
				id: "forever",
				type: "permanent_delete",
				timestamp: 2,
			}),
		);
		const requests: TestWriteOptions[] = [];
		const client = outboundApiClient() as any;
		client.items.trash = async (id: string, options: TestWriteOptions) => {
			requests.push(options);
			return { ...appliedOutcome("trash_item", id, 2), etag: '"2"' };
		};
		client.items.deletePermanently = async (
			id: string,
			options: TestWriteOptions,
		) => {
			requests.push(options);
			return {
				...appliedOutcome("permanently_delete_item", id, 3),
				etag: '"3"',
			};
		};

		await queue.drain(() => client);

		expect(requests[0]).toEqual({ etag: '"1"', idempotencyKey: "trash" });
		expect(requests[1]?.etag).toBe('"2"');
		expect(requests[1]?.idempotencyKey).not.toBe("forever");
	});

	for (const [storageKind, createStorage] of [
		["atomic update", () => new AtomicMemoryStorage()],
		["memory update", () => new MemoryStorage()],
	] as const) {
		for (const terminalStatus of ["conflicted", "failed"] as const) {
			test(`ACK chaining with ${storageKind} preserves later ${terminalStatus} history`, async () => {
				const queue = new OutboundQueue(createStorage(), "self_client");
				await queue.enqueue(
					buildDeleteMutation("account_a", "item_a", {
						id: "acknowledged-command",
					}),
				);
				await queue.enqueue(
					buildDeleteMutation("account_a", "item_a", {
						id: "terminal-history",
						baseVersion: 7,
						attemptId: "terminal-attempt",
						status: terminalStatus,
						lastError: "terminal reason",
						timestamp: 2,
					}),
				);
				const client = outboundApiClient() as any;
				client.items.trash = async (id: string) => ({
					...appliedOutcome("trash_item", id, 2),
					etag: '"2"',
				});

				await queue.drain(() => client);

				expect(queue.getCommands("account_a")).toMatchObject([
					{
						id: "terminal-history",
						baseVersion: 7,
						attemptId: "terminal-attempt",
						status: terminalStatus,
						lastError: "terminal reason",
					},
				]);
			});
		}
	}

	/**
	 * Favourite/trash/restore advance the server's `version` without resealing ciphertext, so the
	 * local projection lags. Rebasing a chained edit onto the acknowledged version makes the
	 * server stamp an `encryption_version` the ciphertext was never sealed under: the GCM AAD no
	 * longer verifies and the Item is permanently undecryptable.
	 */
	for (const [storageKind, createStorage] of [
		["atomic update", () => new AtomicMemoryStorage()],
		["memory update", () => new MemoryStorage()],
	] as const) {
		test(`does not rebase a chained ciphertext command onto a metadata ACK (${storageKind})`, async () => {
			const queue = new OutboundQueue(createStorage(), "self_client", {
				apply: async () => undefined,
				acknowledge: async () => undefined,
				preserveConflict: async () => undefined,
			});
			await queue.enqueue(
				buildDeleteMutation("account_a", "item_a", {
					id: "favorite",
					type: "toggle_favorite",
					favorite: true,
					baseVersion: 1,
				}),
			);
			await queue.enqueue(
				buildDeleteMutation("account_a", "item_a", {
					id: "edit",
					type: "update",
					baseVersion: 1,
					timestamp: 2,
					encryptedPayload: {
						vaultKeyVersion: 1,
						encryptedData: "offline_cipher",
						encryptionIv: "offline_iv",
						encryptionAlgorithm: "AES-GCM-AAD-V1",
						// Sealed against the version the CAS-guarded write would land on.
						encryptionVersion: 2,
						encryptedByUserId: "user_1",
					},
				}),
			);

			// Stands in for the server: CAS on `version`, and `encryption_version` follows it only
			// for writes that carry ciphertext.
			let version = 1;
			let encryptionVersion = 1;
			const stampedEncryptionVersions: number[] = [];
			const requireCas = (options: TestWriteOptions) => {
				if (options.etag !== `"${version}"`) throw conflictError(412);
			};
			const client = outboundApiClient() as any;
			client.items.get = async () => ({
				...apiResult(
					serverEncryptedItem({
						id: "item_a",
						vaultId: "vault_1",
						category: "login",
						favorite: true,
						encryptedData: "server_cipher",
						encryptionIv: "server_iv",
						encryptionAlgorithm: "AES-GCM-AAD-V1",
						version,
						encryptionVersion,
						encryptedByUserId: "user_1",
						lastModifiedBy: "user_1",
						createdAt: "2026-08-01T00:00:00.000Z",
						updatedAt: "2026-08-02T00:00:00.000Z",
						deletedAt: null,
						attachments: [],
					}),
				),
				etag: `"${version}"`,
			});
			client.items.setFavorite = async (
				itemId: string,
				_input: unknown,
				options: TestWriteOptions,
			) => {
				requireCas(options);
				version += 1;
				return {
					...appliedOutcome("set_item_favorite", itemId, version),
					etag: `"${version}"`,
				};
			};
			client.items.update = async (
				itemId: string,
				_input: unknown,
				options: TestWriteOptions,
			) => {
				requireCas(options);
				version += 1;
				encryptionVersion = version;
				stampedEncryptionVersions.push(encryptionVersion);
				return {
					...appliedOutcome("update_item", itemId, version),
					etag: `"${version}"`,
				};
			};

			await queue.drain(() => client);
			await queue.drain(() => client);

			expect(
				stampedEncryptionVersions.filter((stamped) => stamped !== 2),
			).toEqual([]);
			expect(queue.getCommands("account_a")).toMatchObject([
				{ id: "edit", baseVersion: 1, status: "conflicted" },
			]);
		});
	}

	test("reconciles an acknowledgement before removing its durable command", async () => {
		let pendingDuringAcknowledgement = -1;
		const acknowledgements: Array<{
			operationId: string;
			entityId: string;
			version: number | undefined;
		}> = [];
		const queue = new OutboundQueue(new MemoryStorage(), "self_client", {
			apply: async () => undefined,
			acknowledge: async (command, acknowledgement) => {
				pendingDuringAcknowledgement = queue.getPendingCount();
				acknowledgements.push({
					operationId: command.operationId ?? command.id,
					entityId: acknowledgement.entityId,
					version: acknowledgement.version,
				});
			},
		});
		await queue.enqueue(
			buildDeleteMutation("account_a", "item_a", { id: "trash" }),
		);
		const client = outboundApiClient() as any;
		client.items.trash = async (id: string) => ({
			...appliedOutcome("trash_item", id, 2),
			etag: '"2"',
		});

		await queue.drain(() => client);

		expect(pendingDuringAcknowledgement).toBe(1);
		expect(acknowledgements).toEqual([
			{ operationId: "trash", entityId: "item_a", version: 2 },
		]);
		expect(queue.getPendingCount()).toBe(0);
	});

	test("names the Vault of an update and sends a moved Item with its files", async () => {
		const acknowledgements: Array<{
			type: string;
			baseVersion: number;
			aadVersion: number | undefined;
			serverVersion: number | undefined;
		}> = [];
		const queue = new OutboundQueue(new MemoryStorage(), "self_client", {
			apply: async () => undefined,
			acknowledge: async (command, acknowledgement) => {
				acknowledgements.push({
					type: command.type,
					baseVersion: command.baseVersion,
					aadVersion: command.encryptedPayload?.encryptionVersion,
					serverVersion: acknowledgement.version,
				});
			},
		});
		const encryptedPayload = {
			encryptedData: "new_ciphertext",
			encryptionIv: "new_iv",
			encryptionAlgorithm: "AES-GCM-AAD-V1",
			encryptionVersion: 7,
			encryptedByUserId: "local_author",
			vaultKeyVersion: 1,
		};
		const attachments = [
			{
				attachmentId: "attachment_1",
				expectedEnvelopeVersion: 1,
				encryptedAttachmentKey: "wrapped_key",
				attachmentKeyIv: "key_iv",
				attachmentKeyAlgorithm: "AES-GCM-AAD-V1",
				encryptedName: "name",
				encryptionIv: "name_iv",
				encryptedContentType: "content_type",
				encryptedContentTypeIv: "content_type_iv",
				encryptionAlgorithm: "AES-GCM-AAD-V1",
			},
		];
		await queue.enqueue(
			buildDeleteMutation("account_a", "updated_item", {
				type: "update",
				baseVersion: 6,
				encryptedPayload,
			}),
		);
		await queue.enqueue(
			buildDeleteMutation("account_a", "moved_item", {
				type: "move",
				baseVersion: 6,
				targetVaultId: "vault_2",
				encryptedPayload,
				attachments,
			}),
		);
		const requests = new Map<
			string,
			{ input: Record<string, unknown>; options: TestWriteOptions }
		>();
		const client = outboundApiClient() as any;
		client.items.update = async (
			itemId: string,
			input: Record<string, unknown>,
			options: TestWriteOptions,
		) => {
			requests.set(itemId, { input, options });
			return { ...appliedOutcome("update_item", itemId, 7), etag: '"7"' };
		};
		client.items.move = async (
			itemId: string,
			input: Record<string, unknown>,
			options: TestWriteOptions,
		) => {
			requests.set(itemId, { input, options });
			return { ...appliedOutcome("move_item", itemId, 7), etag: '"7"' };
		};

		await queue.drain(() => client);

		expect(requests.get("updated_item")?.input).toEqual({
			vaultId: "vault_1",
			vaultKeyVersion: 1,
			encryptedData: "new_ciphertext",
			encryptionIv: "new_iv",
			encryptionAlgorithm: "AES-GCM-AAD-V1",
		});
		expect(requests.get("moved_item")?.input).toEqual({
			sourceVaultId: "vault_1",
			targetVaultId: "vault_2",
			targetVaultKeyVersion: 1,
			encryptedData: "new_ciphertext",
			encryptionIv: "new_iv",
			encryptionAlgorithm: "AES-GCM-AAD-V1",
			attachments,
		});
		expect(requests.get("updated_item")?.options.etag).toBe('"6"');
		expect(requests.get("moved_item")?.options.etag).toBe('"6"');
		expect(acknowledgements).toEqual([
			{ type: "update", baseVersion: 6, aadVersion: 7, serverVersion: 7 },
			{ type: "move", baseVersion: 6, aadVersion: 7, serverVersion: 7 },
		]);
	});

	test("keeps an attempt ID across a lost-response retry", async () => {
		let now = 10_000;
		const queue = new OutboundQueue(
			new MemoryStorage(),
			"self_client",
			undefined,
			() => now,
		);
		await queue.enqueue(buildDeleteMutation("account_a", "item_a"));
		const attempts: string[] = [];
		let fail = true;
		const client = outboundApiClient({
			trash: async (_id, options) => {
				attempts.push(options?.idempotencyKey ?? "");
				if (fail) throw networkError();
			},
		});

		await queue.drain(() => client);
		expect(queue.getNextRetryAt()).toBe(11_000);
		await queue.drain(() => client);
		expect(attempts).toHaveLength(1);
		now = 11_000;
		fail = false;
		await queue.drain(() => client);

		expect(attempts).toHaveLength(2);
		expect(attempts[1]).toBe(attempts[0]);
	});

	test("persists a cross-account retry before its semantic executor or any child is contacted", async () => {
		let now = 10_000;
		let acquisitions = 0;
		const executed: PendingMutation[] = [];
		const storage = new MemoryStorage();
		const reconciler = {
			apply: async () => undefined,
			executeSemanticCommand: async (command: PendingMutation) => {
				executed.push(structuredClone(command));
				return { entityId: command.entityId, etag: '"8"', version: 8 };
			},
			acknowledge: async () => undefined,
		};
		const queue = new OutboundQueue(
			storage,
			"self_client",
			reconciler,
			() => now,
		);
		await queue.enqueue(
			buildDeleteMutation("account_a", "item_a", {
				id: "source-command:cross-move",
				operationId: "semantic:cross-move",
				attemptId: "original-attachment-attempt",
				type: "cross_account_move",
				accountEmail: "person@example.test",
				targetAccountId: "account_b",
				targetVaultId: "vault_b",
				targetItemId: "item_b",
				category: "login",
				encryptedPayload: {
					vaultKeyVersion: 1,
					encryptedData: "original-destination-ciphertext",
					encryptionIv: "original-destination-iv",
					encryptionAlgorithm: "AES-GCM-AAD-V1",
					encryptionVersion: 1,
					encryptedByUserId: "destination-user",
				},
				baseVersion: 6,
			}),
		);
		const original = structuredClone(queue.getCommands("account_a")[0]);
		if (!original)
			throw new Error("Enqueue did not retain the cross-account command");
		await queue.drain(async () => {
			acquisitions += 1;
			throw networkError();
		});
		const retry = queue.getCommands("account_a")[0];
		if (!retry)
			throw new Error(
				"Client acquisition failure lost the cross-account command",
			);
		expect(acquisitions).toBe(1);
		expect(executed).toEqual([]);
		expect(retry.attemptId).toBeTruthy();
		expect(retry.attemptId).not.toBe(original.attemptId);
		expect(retry).toEqual({
			...original,
			attemptId: retry.attemptId,
			retryCount: 1,
			status: "retrying",
			lastError: "network down",
			nextAttemptAt: 11_000,
		});
		expect(
			await storage.get<Record<string, PendingMutation[]>>(
				"bittery_pending_mutation_queues_v3",
			),
		).toEqual({
			account_a: [retry],
		});
		const reopened = new OutboundQueue(
			storage,
			"reopened_client",
			reconciler,
			() => now,
		);
		await reopened.restore();
		expect(reopened.getCommands("account_a")).toEqual([retry]);
		const getClient = () => {
			acquisitions += 1;
			return outboundApiClient();
		};
		now = 10_999;
		await reopened.drain(getClient);
		expect(acquisitions).toBe(1);
		expect(executed).toEqual([]);
		now = 11_000;
		await reopened.drain(getClient);
		expect(acquisitions).toBe(2);
		expect(executed).toEqual([retry]);
		expect(reopened.getPendingCount()).toBe(0);
	});

	test("rotates a cross-account move attachment attempt after a network failure", async () => {
		let now = 10_000;
		const attempts: string[] = [];
		let fail = true;
		const queue = new OutboundQueue(
			new MemoryStorage(),
			"self_client",
			{
				apply: async () => undefined,
				executeSemanticCommand: async (command) => {
					attempts.push(command.attemptId ?? command.id);
					if (fail) throw networkError();
					return { entityId: command.entityId, etag: '"3"', version: 3 };
				},
				acknowledge: async () => undefined,
			},
			() => now,
		);
		await queue.enqueue(
			buildDeleteMutation("account_a", "item_a", {
				id: "move_1",
				operationId: "move_1",
				attemptId: "move_1:first-attempt",
				type: "cross_account_move",
				targetAccountId: "account_b",
				targetVaultId: "vault_b",
				targetItemId: "item_b",
			}),
		);

		await queue.drain(() => outboundApiClient());
		now = 11_000;
		fail = false;
		await queue.drain(() => outboundApiClient());

		expect(attempts).toHaveLength(2);
		expect(attempts[0]).toBe("move_1:first-attempt");
		expect(attempts[1]).not.toBe(attempts[0]);
	});

	test("rebases a metadata command after 412 with a fresh attempt ID", async () => {
		const queue = new OutboundQueue(new MemoryStorage(), "self_client");
		await queue.enqueue(buildDeleteMutation("account_a", "item_a"));
		const requests: TestWriteOptions[] = [];
		let first = true;
		const client = outboundApiClient() as any;
		client.items.get = async () => ({
			...apiResult({ id: "item_a", version: 2 }),
			etag: '"2"',
		});
		client.items.trash = async (id: string, options: TestWriteOptions) => {
			requests.push(options);
			if (first) {
				first = false;
				throw conflictError(412);
			}
			return { ...appliedOutcome("trash_item", id, 3), etag: '"3"' };
		};

		await queue.drain(() => client);

		expect(requests.map((request) => request.etag)).toEqual(['"1"', '"2"']);
		expect(requests[1]?.idempotencyKey).not.toBe(requests[0]?.idempotencyKey);
		expect(queue.getPendingCount()).toBe(0);
	});

	test("rebases a metadata command after a retained version-conflict rejection", async () => {
		const queue = new OutboundQueue(new MemoryStorage(), "self_client");
		await queue.enqueue(buildDeleteMutation("account_a", "item_a"));
		const requests: TestWriteOptions[] = [];
		let first = true;
		const client = outboundApiClient() as any;
		client.items.get = async () => ({
			...apiResult({ id: "item_a", version: 2 }),
			etag: '"2"',
		});
		client.items.trash = async (id: string, options: TestWriteOptions) => {
			requests.push(options);
			if (first) {
				first = false;
				// The Server no longer says "stale version" with a status code; it retains the
				// rejection and answers `200`. The queue must still rebase rather than fail.
				return apiResult({
					operationId: options.idempotencyKey,
					kind: "trash_item",
					result: { status: "rejected", code: "item_version_conflict" },
				});
			}
			return { ...appliedOutcome("trash_item", id, 3), etag: '"3"' };
		};

		await queue.drain(() => client);

		expect(requests.map((request) => request.etag)).toEqual(['"1"', '"2"']);
		expect(requests[1]?.idempotencyKey).not.toBe(requests[0]?.idempotencyKey);
		expect(queue.getPendingCount()).toBe(0);
	});

	test("marks encrypted updates conflicted instead of silently rebasing", async () => {
		const authoritativeSnapshots: Array<{
			version: number;
			encryptedData: string;
		}> = [];
		const preservedCopyIds: string[] = [];
		const queue = new OutboundQueue(new MemoryStorage(), "self_client", {
			apply: async () => undefined,
			acknowledge: async () => undefined,
			preserveConflict: async (command) => {
				if (!command.conflictCopyId) return undefined;
				preservedCopyIds.push(command.conflictCopyId);
				return buildDeleteMutation("account_a", command.conflictCopyId, {
					id: `copy:${command.operationId ?? command.id}`,
					operationId: `copy:${command.operationId ?? command.id}`,
					type: "create",
					category: "login",
					baseVersion: 0,
					encryptedPayload: {
						vaultKeyVersion: 1,
						encryptedData: "conflict_cipher",
						encryptionIv: "conflict_iv",
						encryptionAlgorithm: "AES-GCM-AAD-V1",
						encryptionVersion: 1,
						encryptedByUserId: "user_1",
					},
				});
			},
			reconcileAuthoritative: async (_command, item) => {
				authoritativeSnapshots.push({
					version: item.version,
					encryptedData: item.encryptedData,
				});
			},
		});
		await queue.enqueue(
			buildDeleteMutation("account_a", "item_a", {
				type: "update",
				encryptedPayload: {
					vaultKeyVersion: 1,
					encryptedData: "cipher",
					encryptionIv: "iv",
					encryptionAlgorithm: "AES-GCM-AAD-V1",
					encryptionVersion: 1,
					encryptedByUserId: "user_1",
				},
			}),
		);
		let getCalls = 0;
		const client = outboundApiClient() as any;
		client.items.get = async () => {
			getCalls += 1;
			return apiResult(
				serverEncryptedItem({
					id: "item_a",
					vaultId: "vault_1",
					category: "login",
					favorite: false,
					encryptedData: "server_cipher",
					encryptionIv: "server_iv",
					encryptionAlgorithm: "AES-GCM-AAD-V1",
					version: 2,
					lastModifiedBy: "other_user",
					encryptionVersion: 2,
					encryptedByUserId: "other_user",
					createdAt: "2026-08-01T00:00:00.000Z",
					updatedAt: "2026-08-02T00:00:00.000Z",
					deletedAt: null,
					attachments: [],
				}),
			);
		};
		client.items.update = async () => {
			throw conflictError(412);
		};
		client.items.create = async (_vaultId: string, itemId: string) => ({
			...apiResult({
				operationId: itemId,
				kind: "create_item" as const,
				result: { status: "applied" as const, itemId, version: 1 },
			}),
			etag: '"1"',
		});

		await queue.drain(() => client);

		expect(getCalls).toBe(1);
		expect(authoritativeSnapshots).toEqual([
			{ version: 2, encryptedData: "server_cipher" },
		]);
		expect(queue.getCommands("account_a")[0]?.status).toBe("conflicted");
		expect(preservedCopyIds).toHaveLength(1);
		expect(preservedCopyIds[0]).toBeString();
		expect(preservedCopyIds[0]).toBe(
			queue.getCommands("account_a")[0]?.conflictCopyId,
		);
	});

	test("reconciles newer authority before persisting an immutable conflicted Update", async () => {
		const storage = new MemoryStorage();
		const ordering: string[] = [];
		let reconciledItem: unknown;
		let preservedCommand: PendingMutation | undefined;
		const reconciliationEntered = Promise.withResolvers<void>();
		const releaseReconciliation = Promise.withResolvers<void>();
		let queue: OutboundQueue;
		queue = new OutboundQueue(storage, "self_client", {
			apply: async () => undefined,
			acknowledge: async () => undefined,
			reconcileAuthoritative: async (command, item) => {
				ordering.push("reconcile-authority-started");
				const current = queue.getCommands("account_a")[0];
				if (!current)
					throw new Error("pending Update disappeared before reconcile");
				expect(command).toEqual(current);
				expect(command.status).toBe("pending");
				expect(command.baseVersion).toBe(6);
				reconciledItem = structuredClone(item);
				reconciliationEntered.resolve();
				await releaseReconciliation.promise;
				ordering.push("reconcile-authority-completed");
			},
			preserveConflict: async (command) => {
				ordering.push("preserve-conflict");
				preservedCommand = structuredClone(command);
				return undefined;
			},
		});
		const sourceCommand: PendingMutation = {
			accountId: "account_a",
			accountEmail: "Person@example.test",
			id: "source-command:update",
			operationId: "semantic:update",
			attemptId: "attempt:update",
			type: "update",
			entityId: "item:offline",
			vaultId: "vault:offline",
			encryptedPayload: {
				vaultKeyVersion: 1,
				encryptedData: "sealed-local-ciphertext",
				encryptionIv: "sealed-local-iv",
				encryptionAlgorithm: "AES-GCM-AAD-V1",
				encryptionVersion: 7,
				encryptedByUserId: "original-user",
			},
			baseVersion: 6,
			timestamp: 1_700_000_002_000,
			retryCount: 0,
		};
		await queue.enqueue(sourceCommand);
		const pendingCommand = structuredClone(queue.getCommands("account_a")[0]);
		if (!pendingCommand) throw new Error("enqueued Update was not retained");
		expect(pendingCommand).toEqual({ ...sourceCommand, status: "pending" });

		const client = outboundApiClient() as any;
		client.items.update = async (
			itemId: string,
			input: unknown,
			options: TestWriteOptions,
		) => {
			ordering.push("update-attempt");
			expect(itemId).toBe("item:offline");
			expect(input).toEqual({
				vaultId: "vault:offline",
				vaultKeyVersion: 1,
				encryptedData: "sealed-local-ciphertext",
				encryptionIv: "sealed-local-iv",
				encryptionAlgorithm: "AES-GCM-AAD-V1",
			});
			expect(options).toEqual({
				etag: '"6"',
				idempotencyKey: "attempt:update",
			});
			throw conflictError(412);
		};
		client.items.get = async (itemId: string) => {
			ordering.push("get-current-authority");
			expect(itemId).toBe("item:offline");
			return apiResult(
				serverEncryptedItem({
					id: "item:offline",
					vaultId: "vault:offline",
					category: "login",
					favorite: true,
					encryptedData: "current-server-ciphertext",
					encryptionIv: "current-server-iv",
					encryptionAlgorithm: "AES-GCM-AAD-V1",
					version: 9,
					lastModifiedBy: "current-server-user",
					encryptionVersion: 4,
					encryptedByUserId: "current-server-user",
					createdAt: "2026-09-20T00:00:00.000Z",
					updatedAt: "2026-09-21T00:00:00.000Z",
					deletedAt: null,
					attachments: [],
				}),
			);
		};

		const drain = queue.drain(() => client);
		await reconciliationEntered.promise;
		let blockedAssertion: unknown;
		try {
			// A missing production await can cross several already-resolved persistence promises.
			// Yield enough microtasks to make that bug observable without extending wall-clock time.
			for (let index = 0; index < 8; index += 1) await Promise.resolve();
			expect(ordering).toEqual([
				"update-attempt",
				"get-current-authority",
				"reconcile-authority-started",
			]);
			expect(queue.getCommands("account_a")).toEqual([pendingCommand]);
			expect(preservedCommand).toBeUndefined();
		} catch (error) {
			blockedAssertion = error;
		} finally {
			releaseReconciliation.resolve();
		}
		await drain;
		await queue.whenPersisted();
		if (blockedAssertion) throw blockedAssertion;

		expect(ordering).toEqual([
			"update-attempt",
			"get-current-authority",
			"reconcile-authority-started",
			"reconcile-authority-completed",
			"preserve-conflict",
		]);
		expect(reconciledItem).toEqual({
			id: "item:offline",
			vaultId: "vault:offline",
			accountId: "account_a",
			accountEmail: "Person@example.test",
			category: "login",
			favorite: true,
			encryptedData: "current-server-ciphertext",
			encryptionIv: "current-server-iv",
			encryptionAlgorithm: "AES-GCM-AAD-V1",
			version: 9,
			lastModifiedBy: "current-server-user",
			encryptionVersion: 4,
			encryptedByUserId: "current-server-user",
			createdAt: "2026-09-20T00:00:00.000Z",
			updatedAt: "2026-09-21T00:00:00.000Z",
			deletedAt: null,
			attachments: [],
		});
		const durable = queue.getCommands("account_a")[0];
		if (!durable) throw new Error("conflicted Update was not retained");
		expect(durable.conflictCopyId).toBeString();
		expect(durable).toEqual({
			...pendingCommand,
			status: "conflicted",
			lastError: "The Item changed on another device",
			conflictCopyId: durable.conflictCopyId,
		});
		expect(durable.nextAttemptAt).toBeUndefined();
		expect(preservedCommand).toEqual(durable);

		const reopened = new OutboundQueue(storage, "fresh_client");
		await reopened.restore();
		expect(reopened.getCommands("account_a")).toEqual([durable]);
	});

	test("treats a remotely deleted encrypted base as a content conflict", async () => {
		const queue = new OutboundQueue(new MemoryStorage(), "self_client");
		await queue.enqueue(
			buildDeleteMutation("account_a", "item_a", {
				type: "update",
				encryptedPayload: {
					vaultKeyVersion: 1,
					encryptedData: "offline_cipher",
					encryptionIv: "offline_iv",
					encryptionAlgorithm: "AES-GCM-AAD-V1",
					encryptionVersion: 1,
					encryptedByUserId: "user_1",
				},
			}),
		);
		const client = outboundApiClient() as any;
		client.items.update = async () => {
			throw new ApiError(
				{
					type: "https://bittery.com/problems/not-found",
					title: "Not found",
					status: 404,
					code: "NOT_FOUND",
				},
				null,
			);
		};

		await queue.drain(() => client);

		expect(queue.getCommands("account_a")[0]?.status).toBe("conflicted");
	});

	test("sends stable idempotency keys and version ETags", async () => {
		const storage = new MemoryStorage();
		const queue = new OutboundQueue(storage, "self_client");
		queue.enqueue({
			accountId: "account_a",
			id: "mutation_create",
			operationId: "operation_create",
			attemptId: "attempt_create",
			type: "create",
			entityId: "item_new",
			vaultId: "vault_1",
			category: "login",
			encryptedPayload: {
				vaultKeyVersion: 1,
				encryptedData: "cipher",
				encryptionIv: "iv",
				encryptionAlgorithm: "AES-GCM-AAD-V1",
				encryptionVersion: 1,
				encryptedByUserId: "user_1",
			},
			baseVersion: 0,
			timestamp: 1,
			retryCount: 0,
		});
		queue.enqueue({
			accountId: "account_a",
			id: "mutation_update",
			type: "update",
			entityId: "item_existing",
			vaultId: "vault_1",
			encryptedPayload: {
				vaultKeyVersion: 1,
				encryptedData: "cipher",
				encryptionIv: "iv",
				encryptionAlgorithm: "AES-GCM-AAD-V1",
				encryptionVersion: 1,
				encryptedByUserId: "user_1",
			},
			baseVersion: 7,
			timestamp: 2,
			retryCount: 0,
		});
		const sentOptions = new Map<string, TestWriteOptions | undefined>();

		await queue.drain(() =>
			outboundApiClient({
				create: async (_itemId, options) => {
					sentOptions.set("create", options);
					return undefined;
				},
				update: async (_itemId, options) => {
					sentOptions.set("update", options);
				},
			}),
		);

		expect(sentOptions.get("create")).toEqual({
			idempotencyKey: "operation_create",
		});
		expect(sentOptions.get("update")).toEqual({
			etag: '"7"',
			idempotencyKey: "mutation_update",
		});
	});

	test("stops retrying a retained semantic create rejection", async () => {
		const rejected: Array<{ operationId: string; code: string }> = [];
		const queue = new OutboundQueue(new MemoryStorage(), "self_client", {
			apply: async () => undefined,
			acknowledge: async () => undefined,
			reject: async (command, code) => {
				rejected.push({
					operationId: command.operationId ?? command.id,
					code,
				});
			},
		});
		await queue.enqueue({
			accountId: "account_a",
			id: "mutation_rejected_create",
			type: "create",
			entityId: "item_rejected",
			vaultId: "vault_1",
			category: "login",
			encryptedPayload: {
				vaultKeyVersion: 1,
				encryptedData: "cipher",
				encryptionIv: "iv",
				encryptionAlgorithm: "AES-GCM-AAD-V1",
				encryptionVersion: 1,
				encryptedByUserId: "user_1",
			},
			baseVersion: 0,
			timestamp: 1,
			retryCount: 0,
		});
		let attempts = 0;
		const client = outboundApiClient({
			create: async () => {
				attempts += 1;
				return "vault_read_only";
			},
		});

		await queue.drain(() => client);
		await queue.drain(() => client);

		expect(attempts).toBe(1);
		expect(queue.getCommands("account_a")[0]?.status).toBe("failed");
		expect(queue.getCommands("account_a")[0]?.lastError).toContain(
			"vault_read_only",
		);
		expect(rejected).toEqual([
			{
				operationId: "mutation_rejected_create",
				code: "vault_read_only",
			},
		]);
	});

	test("work sealed under a replaced Vault key stays visible as failed", async () => {
		const sent: unknown[] = [];
		const queue = new OutboundQueue(new MemoryStorage(), "self_client");
		await queue.enqueue({
			accountId: "account_a",
			id: "outdated_create",
			type: "create",
			entityId: "item_outdated",
			vaultId: "vault_1",
			category: "login",
			encryptedPayload: {
				vaultKeyVersion: 4,
				encryptedData: "cipher",
				encryptionIv: "iv",
				encryptionAlgorithm: "AES-GCM-AAD-V1",
				encryptionVersion: 1,
				encryptedByUserId: "user_1",
			},
			baseVersion: 0,
			timestamp: 1,
			retryCount: 0,
		});
		const client = outboundApiClient({
			create: async () => "vault_key_superseded",
		});
		const create = client.items.create;
		client.items.create = (vaultId, itemId, input, options) => {
			sent.push(input);
			return create(vaultId, itemId, input, options);
		};

		await queue.drain(() => client);
		await queue.drain(() => client);

		expect(sent).toMatchObject([{ vaultKeyVersion: 4 }]);
		expect(queue.getCommands("account_a")).toMatchObject([
			{
				status: "failed",
				lastError: expect.stringContaining("vault_key_superseded"),
				encryptedPayload: { encryptedData: "cipher" },
			},
		]);
	});

	test("acknowledges a queued create from an applied outcome discovered by Sync", async () => {
		const acknowledged: string[] = [];
		const queue = new OutboundQueue(new MemoryStorage(), "self_client", {
			apply: async () => undefined,
			acknowledge: async (_command, result) => {
				acknowledged.push(`${result.entityId}:${result.version}`);
			},
		});
		await queue.enqueue({
			accountId: "account_a",
			id: "mutation_applied_create",
			operationId: "operation_applied_create",
			attemptId: "attempt_applied_create",
			type: "create",
			entityId: "item_applied",
			vaultId: "vault_1",
			category: "login",
			encryptedPayload: {
				vaultKeyVersion: 1,
				encryptedData: "cipher",
				encryptionIv: "iv",
				encryptionAlgorithm: "AES-GCM-AAD-V1",
				encryptionVersion: 1,
				encryptedByUserId: "user_1",
			},
			baseVersion: 0,
			timestamp: 1,
			retryCount: 0,
		});

		await queue.reconcileCreateItemOutcome("account_a", {
			operationId: "operation_applied_create",
			kind: "create_item",
			result: { status: "applied", itemId: "item_applied", version: 1 },
		});

		expect(acknowledged).toEqual(["item_applied:1"]);
		expect(queue.getCommands("account_a")).toEqual([]);
	});

	test("one account's failure does not starve other accounts' queues", async () => {
		const storage = new MemoryStorage();
		const queue = new OutboundQueue(storage, "self_client");

		// account_a sorts before account_b, so it is drained first.
		queue.enqueue(buildDeleteMutation("account_a", "item_a"));
		queue.enqueue(buildDeleteMutation("account_b", "item_b"));

		const deletedByAccount = new Map<string, string[]>();
		const makeClient = (accountId: string, shouldFail: boolean) =>
			outboundApiClient({
				trash: async (itemId) => {
					if (shouldFail) {
						throw networkError();
					}
					const done = deletedByAccount.get(accountId) ?? [];
					done.push(itemId);
					deletedByAccount.set(accountId, done);
				},
			});

		await queue.drain((accountId) =>
			makeClient(accountId, accountId === "account_a"),
		);

		// account_a hit a network error and was retained for retry, but the
		// failure must NOT prevent account_b from draining.
		expect(deletedByAccount.get("account_b")).toEqual(["item_b"]);
		expect(queue.hasPendingForItem("item_a")).toBe(true);
		expect(queue.hasPendingForItem("item_b")).toBe(false);
		expect(queue.getPendingCount()).toBe(1);
	});

	test("one account's client creation failure does not starve another account", async () => {
		const queue = new OutboundQueue(new MemoryStorage(), "self_client");
		await queue.enqueue(buildDeleteMutation("account_a", "item_a"));
		await queue.enqueue(buildDeleteMutation("account_b", "item_b"));
		const sent: string[] = [];

		await queue.drain((accountId) => {
			if (accountId === "account_a") throw new Error("locked account");
			return outboundApiClient({
				trash: async (id) => {
					sent.push(id);
				},
			});
		});

		expect(sent).toEqual(["item_b"]);
		expect(queue.hasPendingForItem("item_a")).toBe(true);
	});

	test("serializes concurrent drains so mutations are not double-sent", async () => {
		const storage = new MemoryStorage();
		const queue = new OutboundQueue(storage, "self_client");

		queue.enqueue(buildDeleteMutation("account_a", "item_a"));
		queue.enqueue(buildDeleteMutation("account_b", "item_b"));

		const deleteCalls: string[] = [];
		let inFlight = 0;
		let observedConcurrency = 0;
		const client = outboundApiClient({
			trash: async (itemId) => {
				inFlight += 1;
				observedConcurrency = Math.max(observedConcurrency, inFlight);
				await new Promise((resolve) => setTimeout(resolve, 5));
				deleteCalls.push(itemId);
				inFlight -= 1;
			},
		});

		// Kick off two overlapping drains against the shared queue.
		await Promise.all([queue.drain(() => client), queue.drain(() => client)]);

		// Each mutation is processed exactly once and never concurrently.
		expect(deleteCalls.sort()).toEqual(["item_a", "item_b"]);
		expect(observedConcurrency).toBe(1);
		expect(queue.getPendingCount()).toBe(0);
	});
});

describe("outbound push independence from the event stream", () => {
	function orchestratorWithQueue(
		queue: OutboundQueue,
		client: OutboundQueueApiClient,
	): SyncOrchestrator {
		return new SyncOrchestrator({
			syncManager: {
				clientId: "self_client",
				storage: new MemoryStorage(),
			},
			apiClient: testApiClient(),
			itemCache: stubItemCache(),
			itemCacheAccountId: "account_a",
			outboundQueue: queue,
			getClientForAccount: () => client,
		});
	}

	// The SSE stream is a read-path hint. Gating writes on it stranded every
	// mutation whenever the stream was down, connecting, or never opened.
	test("pushes a queued mutation while the event stream is disconnected", async () => {
		const storage = new MemoryStorage();
		const queue = new OutboundQueue(storage, "self_client");
		const trashed: string[] = [];
		const orchestrator = orchestratorWithQueue(
			queue,
			outboundApiClient({
				trash: async (itemId) => {
					trashed.push(itemId);
				},
			}),
		);

		expect(orchestrator.getStatus().connectionStatus).toBe("disconnected");
		queue.enqueue(buildDeleteMutation("account_a", "item_a"));
		await sleep(10);

		expect(trashed).toEqual(["item_a"]);
		expect(queue.getPendingCount()).toBe(0);

		orchestrator.dispose();
	});

	test("pushes a mutation enqueued while a drain is already in flight", async () => {
		const storage = new MemoryStorage();
		const queue = new OutboundQueue(storage, "self_client");
		const trashed: string[] = [];
		const orchestrator = orchestratorWithQueue(
			queue,
			outboundApiClient({
				trash: async (itemId) => {
					await sleep(10);
					trashed.push(itemId);
				},
			}),
		);

		queue.enqueue(buildDeleteMutation("account_a", "item_a"));
		await sleep(1);
		// Arrives while the first drain is still awaiting its response.
		queue.enqueue(buildDeleteMutation("account_b", "item_b"));
		await sleep(60);

		expect(trashed.sort()).toEqual(["item_a", "item_b"]);
		expect(queue.getPendingCount()).toBe(0);

		orchestrator.dispose();
	});

	// Retry bookkeeping emits a queue change, and draining on that emit re-runs
	// the same failing mutation in a tight loop (seen on WebKit, where every
	// upload failed with "ReadableStream uploading is not supported").
	test("a persistently failing mutation does not re-trigger an endless drain loop", async () => {
		const storage = new MemoryStorage();
		const queue = new OutboundQueue(storage, "self_client");
		let attempts = 0;
		const orchestrator = orchestratorWithQueue(
			queue,
			outboundApiClient({
				trash: async () => {
					attempts += 1;
					throw new Error(
						"NotSupportedError: ReadableStream uploading is not supported",
					);
				},
			}),
		);

		queue.enqueue(buildDeleteMutation("account_a", "item_a"));
		await sleep(50);

		expect(attempts).toBe(1);
		expect(queue.getPendingCount()).toBe(1);

		orchestrator.dispose();
	});

	// The extension enqueues in the popup and drains in the background worker,
	// which restores from storage. Signalling the drain before the write lands
	// makes the worker read a queue that does not contain the mutation yet.
	test("persists an enqueued mutation before whenPersisted resolves", async () => {
		const storage = new MemoryStorage();
		const queue = new OutboundQueue(storage, "self_client");

		queue.enqueue(buildDeleteMutation("account_a", "item_a"));
		await queue.whenPersisted();

		const reader = new OutboundQueue(storage, "other_client");
		await reader.restore();

		expect(reader.getPendingCount()).toBe(1);
		expect(reader.getPendingForItem("item_a")?.type).toBe("delete");
	});

	test("clear is atomic with an enqueue from another execution context", async () => {
		const storage = new GatedAtomicMemoryStorage();
		const clearingQueue = new OutboundQueue(storage, "popup");
		const enqueueingQueue = new OutboundQueue(storage, "worker");
		await clearingQueue.enqueue(buildDeleteMutation("account_a", "old_item"));
		await enqueueingQueue.restore();

		const clearStarted = storage.gateNext();
		const clearing = clearingQueue.clear();
		await clearStarted;
		const enqueueing = enqueueingQueue.enqueue(
			buildDeleteMutation("account_b", "new_item"),
		);
		storage.release();
		await Promise.all([clearing, enqueueing]);

		const restored = new OutboundQueue(storage, "reader");
		await restored.restore();
		expect(restored.getCommands().map((command) => command.entityId)).toEqual([
			"new_item",
		]);
	});
});

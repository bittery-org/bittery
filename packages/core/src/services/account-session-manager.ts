/**
 * AccountSessionManager — single source of truth for multi-account state.
 * Framework-agnostic; platform specifics injected via callbacks.
 *
 * The destructive sequences themselves live in `./account-lifecycle`, which owns
 * durable state (account records, item cache segments, the stored active
 * pointer). What stays here is the volatile half: lock state, the in-memory
 * account list, and the notifications that tell the app both changed.
 */

import type { AccountStore, ItemCache } from "@bittery/storage";
import {
	findAccountById,
	resolveActiveAccountId,
	resolveOrCreateAccountId,
} from "@bittery/storage/account-id";
import type { AccountMetadata, ActiveAccountId } from "@bittery/storage/types";
import {
	type LifecycleDeps,
	type LifecycleOutcome,
	lockAccount as lifecycleLockAccount,
	lockAllAccounts as lifecycleLockAllAccounts,
	removeAccount as lifecycleRemoveAccount,
} from "./account-lifecycle";
import { createStoredAccountApiClient } from "./api-client";
import type {
	MaterialFailureCleanup,
	MaterialPublication,
	MaterialPublicationSource,
} from "./material-publication";
import { MaterialPublicationSupersededError } from "./material-publication";
import { getTravelModeEnforcer } from "./travel-mode-enforcer";

export interface AccountSessionManagerOptions {
	storage: AccountStore;
	/**
	 * Sibling of `storage`. Required because `removeAccount` has to wipe the account's
	 * cached ciphertext, and `AccountStore` cannot reach it. See packages/storage/CONTEXT.md §4.2.
	 */
	itemCache: ItemCache;
	onActiveChanged?: (active: ActiveAccountId) => void | Promise<void>;
	onLockBroadcast?: (reason: string) => void | Promise<void>;
	invalidateQueries?: (keys: string[][]) => void | Promise<void>;
	verifyUnlockPolicy?: (accountId: string) => void | Promise<void>;
	/** Platform lifetime for local restore and state publication. */
	materialPublication?: MaterialPublicationSource;
}

export interface LoginSessionInput {
	email: string;
	userId: string;
	name: string;
	serverUrl: string;
	teamName?: string;
	teamAvatarUrl?: string | null;
	secretKeyHint: string;
}

type LockState = "locked" | "unlocked";

export class AccountSessionManager {
	private accounts: AccountMetadata[] = [];
	private lockState = new Map<string, LockState>();
	private active: ActiveAccountId = null;
	private initialized = false;
	private initialization: Promise<void> | null = null;
	private localInitialization: Promise<void> | null = null;
	private stateTransitionTail: Promise<void> = Promise.resolve();
	private snapshot = 0;
	private readonly listeners = new Set<() => void>();
	private readonly lifecycle: LifecycleDeps;

	constructor(private readonly options: AccountSessionManagerOptions) {
		this.lifecycle = {
			storage: options.storage,
			itemCache: options.itemCache,
		};
	}

	get storage(): AccountStore {
		return this.options.storage;
	}

	get itemCache(): ItemCache {
		return this.options.itemCache;
	}

	subscribe = (listener: () => void): (() => void) => {
		this.listeners.add(listener);
		return () => this.listeners.delete(listener);
	};

	getSnapshot = (): number => this.snapshot;

	private emit(): void {
		this.snapshot++;
		for (const listener of this.listeners) {
			listener();
		}
	}

	/** Serializes every operation that can change durable or projected account state. */
	private runStateTransition<T>(operation: () => Promise<T>): Promise<T> {
		const result = this.stateTransitionTail
			.catch(() => undefined)
			.then(operation);
		this.stateTransitionTail = result.then(
			() => undefined,
			() => undefined,
		);
		return result;
	}

	private async verifyUnlockPolicy(
		accountId: string,
		publication?: MaterialPublication,
		ownedCleanup?: MaterialFailureCleanup,
	): Promise<boolean> {
		const cleanup = ownedCleanup ?? publication?.captureCleanup?.(accountId);
		try {
			if (this.options.verifyUnlockPolicy) {
				await this.options.verifyUnlockPolicy(accountId);
				if (cleanup && !cleanup.isCurrent())
					throw new MaterialPublicationSupersededError();
				return true;
			}

			const enforcer = getTravelModeEnforcer(this.storage, this.itemCache);
			if (!enforcer.isVerified(accountId)) {
				const client = await createStoredAccountApiClient(
					this.storage,
					accountId,
				).catch(() => null);
				await enforcer.verifyForUnlock(accountId, client);
			}
			if (cleanup && !cleanup.isCurrent())
				throw new MaterialPublicationSupersededError();
			return true;
		} catch (error) {
			if (error instanceof MaterialPublicationSupersededError) throw error;
			publication?.check();
			const outcome = cleanup
				? await cleanup.run(() =>
						lifecycleLockAccount(accountId, this.lifecycle),
					)
				: await lifecycleLockAccount(accountId, this.lifecycle);
			if (!outcome) throw new MaterialPublicationSupersededError();
			console.error(
				"[AccountSessionManager] Unlock policy verification failed:",
				accountId,
				error,
				outcome.failures,
			);
			return false;
		}
	}

	async initialize(): Promise<void> {
		if (this.initialized) return;
		const publication = await this.options.materialPublication?.capture();
		this.initialization ??= (async () => {
			await this.initializeLocalVaultStateWithPublication(publication);
			if (!this.initialized)
				await this.runStateTransition(() => this.readRefreshState(publication));
		})().finally(() => {
			this.initialization = null;
		});
		await this.initialization;
	}

	/**
	 * Restores prompt-free local sessions, then loads the account selection and lock
	 * descriptors used to open the local Vault runtime. Travel Mode is restored
	 * independently from its durable cache there; the full session initialize still
	 * performs remote-first verification.
	 */
	async initializeLocalVaultState(): Promise<void> {
		const publication = await this.options.materialPublication?.capture();
		await this.initializeLocalVaultStateWithPublication(publication);
	}

	private async initializeLocalVaultStateWithPublication(
		publication?: MaterialPublication,
	): Promise<void> {
		if (this.localInitialization) {
			await this.localInitialization;
			return;
		}
		const attempt = this.runStateTransition(() =>
			this.loadLocalVaultState(publication),
		);
		this.localInitialization = attempt;
		try {
			await attempt;
		} catch (error) {
			if (this.localInitialization === attempt) {
				this.localInitialization = null;
			}
			throw error;
		}
	}

	private async loadLocalVaultState(
		publication?: MaterialPublication,
	): Promise<void> {
		const accounts = await this.storage.getAccountsList();
		await Promise.all(
			accounts.map(async (account) => {
				if (!publication) {
					await this.storage.tryRestoreSessionWithoutPrompt(account.accountId);
					return;
				}
				publication.check();
				await publication.run(
					account.accountId,
					async (check) => {
						check();
						const alreadyPresent =
							(await this.storage.getMasterUnlockKey(account.accountId)) !==
							null;
						check();
						const restored = await this.storage.tryRestoreSessionWithoutPrompt(
							account.accountId,
						);
						check();
						return { restored, installed: restored && !alreadyPresent };
					},
					(result) => result.installed,
				);
			}),
		);
		const [active, unlocked] = await Promise.all([
			this.storage.getActiveAccount(),
			this.storage.getUnlockedAccounts(),
		]);
		publication?.check();
		this.accounts = accounts;
		this.active =
			active && !resolveActiveAccountId(active, accounts) ? null : active;
		const locallyUnlocked = new Set(unlocked);
		this.lockState.clear();
		for (const account of accounts) {
			this.lockState.set(
				account.accountId,
				locallyUnlocked.has(account.accountId) ? "unlocked" : "locked",
			);
		}
	}

	/** Auth continuations retain their capture; independent refreshes acquire anew. */
	async refresh(publication?: MaterialPublication): Promise<void> {
		const currentPublication =
			publication ?? (await this.options.materialPublication?.capture());
		await this.runStateTransition(() =>
			this.readRefreshState(currentPublication),
		);
	}

	private async readRefreshState(
		publication?: MaterialPublication,
	): Promise<void> {
		publication?.check();
		const unlocked = await this.storage.getUnlockedAccounts();

		const cleanupClaims = new Map<string, MaterialFailureCleanup>();
		const verifiedUnlocked = new Set(
			(
				await Promise.all(
					unlocked.map(async (accountId) => {
						const claim = publication?.captureCleanup?.(accountId);
						if (claim) cleanupClaims.set(accountId, claim);
						return (await this.verifyUnlockPolicy(
							accountId,
							publication,
							claim,
						))
							? accountId
							: null;
					}),
				)
			).filter((accountId): accountId is string => accountId !== null),
		);
		publication?.check();
		const [accounts, active, currentUnlockedIds] = await Promise.all([
			this.storage.getAccountsList(),
			this.storage.getActiveAccount(),
			this.storage.getUnlockedAccounts(),
		]);
		publication?.check();
		const currentUnlocked = new Set(currentUnlockedIds);
		for (const accountId of verifiedUnlocked) {
			const claim = cleanupClaims.get(accountId);
			if (claim && !claim.isCurrent())
				throw new MaterialPublicationSupersededError();
		}
		this.accounts = accounts;
		// An account may have been removed by another surface. Treat an unknown
		// pointer as "no active account" so the normal selection path takes over.
		this.active =
			active && !resolveActiveAccountId(active, accounts) ? null : active;
		this.lockState.clear();
		for (const account of accounts) {
			this.lockState.set(
				account.accountId,
				verifiedUnlocked.has(account.accountId) &&
					currentUnlocked.has(account.accountId)
					? "unlocked"
					: "locked",
			);
		}
		this.initialized = true;
		this.emit();
	}

	/** Close C1-retired descriptors without treating a storage unlock as verified. */
	retireUnlockedProjection(accountIds?: readonly string[]): void {
		for (const accountId of accountIds ?? this.lockState.keys()) {
			this.lockState.set(accountId, "locked");
		}
		this.emit();
	}

	isInitialized(): boolean {
		return this.initialized;
	}

	getAccounts(): AccountMetadata[] {
		return this.accounts;
	}

	getActiveAccount(): ActiveAccountId {
		return this.active;
	}

	getActiveAccountMetadata(): AccountMetadata | null {
		if (!this.active) {
			return null;
		}
		return findAccountById(this.accounts, this.active) ?? null;
	}

	getUnlockedAccountIds(): string[] {
		return Array.from(this.lockState.entries())
			.filter(([, state]) => state === "unlocked")
			.map(([id]) => id);
	}

	isUnlocked(accountId: string): boolean {
		return this.lockState.get(accountId) === "unlocked";
	}

	async switchAccount(accountId: ActiveAccountId): Promise<void> {
		const publication = await this.options.materialPublication?.capture();
		await this.runStateTransition(() =>
			this.switchAccountState(accountId, publication),
		);
	}

	private async switchAccountState(
		accountId: ActiveAccountId,
		publication?: MaterialPublication,
	): Promise<void> {
		if (publication && accountId) {
			await publication.run(
				accountId,
				async (check) => {
					check();
					await this.storage.setActiveAccount(accountId);
					check();
				},
				() => false,
			);
		} else {
			publication?.check();
			await this.storage.setActiveAccount(accountId);
			publication?.check();
		}
		this.active = accountId;
		// Selection changes the visible Vault scope before restore or policy checks
		// can yield to storage, crypto, network, or platform callbacks.
		this.emit();

		if (accountId) {
			const meta = findAccountById(this.accounts, accountId);
			if (meta) {
				meta.lastActiveAt = Date.now();
				// Persist so storage-backed sorting sees the real value after
				// reload. addAccount upserts an existing account by accountId.
				await this.storage.addAccount(meta);
			}
			if (!this.isUnlocked(accountId)) {
				let restored = await this.restoreLocalSession(
					accountId,
					true,
					publication,
				);
				if (restored)
					restored = await this.verifyUnlockPolicy(accountId, publication);
				publication?.check();
				this.lockState.set(accountId, restored ? "unlocked" : "locked");
			}
		}

		this.emit();
		await this.options.onActiveChanged?.(accountId);
		await this.options.invalidateQueries?.([
			["accounts"],
			["auth"],
			["vaults"],
			["items"],
		]);
	}

	async addAccount(metadata: AccountMetadata): Promise<void> {
		const publication = await this.options.materialPublication?.capture();
		await this.runStateTransition(async () => {
			await this.storage.addAccount(metadata);
			await this.readRefreshState(publication);
		});
	}

	async registerLoginAccount(input: LoginSessionInput): Promise<string> {
		const publication = await this.options.materialPublication?.capture();
		return this.runStateTransition(() =>
			this.registerLoginAccountState(input, publication),
		);
	}

	private async registerLoginAccountState(
		input: LoginSessionInput,
		publication?: MaterialPublication,
	): Promise<string> {
		const accounts = await this.storage.getAccountsList();
		const serverUrl = input.serverUrl.replace(/\/$/, "");
		const accountId = resolveOrCreateAccountId(
			accounts,
			serverUrl,
			input.userId,
		);

		const metadata: AccountMetadata = {
			accountId,
			email: input.email,
			userId: input.userId,
			name: input.name,
			serverUrl,
			teamName: input.teamName,
			teamAvatarUrl: input.teamAvatarUrl,
			secretKeyHint: input.secretKeyHint,
			addedAt: Date.now(),
			lastActiveAt: Date.now(),
			biometricEnabled: await this.storage.isBiometricEnabled(accountId),
			insecureTransportConfirmed: false,
		};

		await this.storage.addAccount(metadata);
		await this.storage.setActiveAccount(accountId);
		await this.readRefreshState(publication);
		return accountId;
	}

	async lockAccount(accountId: string): Promise<void> {
		await this.runStateTransition(() => this.lockAccountState(accountId));
	}

	private async lockAccountState(accountId: string): Promise<void> {
		await lifecycleLockAccount(accountId, this.lifecycle);
		this.lockState.set(accountId, "locked");
		this.emit();
		await this.options.invalidateQueries?.([
			["accounts", "unlocked"],
			["auth", "sessionState"],
			["items"],
		]);
	}

	async lockAll(reason = "manual"): Promise<void> {
		await this.runStateTransition(() => this.lockAllState(reason));
	}

	private async lockAllState(reason: string): Promise<void> {
		// `reason` is broadcast metadata for the app, not part of the sequence, so it
		// stops here rather than travelling into the lifecycle module.
		await lifecycleLockAllAccounts(this.lifecycle);
		for (const account of this.accounts) {
			this.lockState.set(account.accountId, "locked");
		}
		this.emit();
		await this.options.onLockBroadcast?.(reason);
		await this.options.invalidateQueries?.([
			["accounts", "unlocked"],
			["auth", "sessionState"],
			["items"],
		]);
	}

	async removeAccount(accountId: string): Promise<LifecycleOutcome> {
		const publication = await this.options.materialPublication?.capture();
		return this.runStateTransition(() =>
			this.removeAccountState(accountId, publication),
		);
	}

	private async removeAccountState(
		accountId: string,
		publication?: MaterialPublication,
	): Promise<LifecycleOutcome> {
		const outcome = await lifecycleRemoveAccount(accountId, this.lifecycle);
		// Re-reads the list, the pointer the module may have moved, and the lock
		// states, then emits — so nothing in-memory has to be patched by hand here.
		await this.readRefreshState(publication);

		if (outcome.wasActive) {
			await this.options.onActiveChanged?.(this.active);
			await this.options.invalidateQueries?.([
				["accounts"],
				["auth"],
				["vaults"],
				["items"],
			]);
		}
		return outcome;
	}

	async unlockAccount(
		accountId: string,
		skipBiometric = false,
		publication?: MaterialPublication,
	): Promise<boolean> {
		const currentPublication =
			publication ?? (await this.options.materialPublication?.capture());
		return this.runStateTransition(() =>
			this.unlockAccountState(accountId, skipBiometric, currentPublication),
		);
	}

	private async restoreLocalSession(
		accountId: string,
		skipBiometric: boolean,
		publication?: MaterialPublication,
	): Promise<boolean> {
		if (!publication)
			return this.storage.tryRestoreSession(skipBiometric, accountId);
		publication.check();
		const result = await publication.run(
			accountId,
			async (check) => {
				check();
				const alreadyPresent =
					(await this.storage.getMasterUnlockKey(accountId)) !== null;
				check();
				const restored = await this.storage.tryRestoreSession(
					skipBiometric,
					accountId,
				);
				check();
				return { restored, installed: restored && !alreadyPresent };
			},
			(result) => result.installed,
		);
		return result.restored;
	}

	private async unlockAccountState(
		accountId: string,
		skipBiometric: boolean,
		publication?: MaterialPublication,
	): Promise<boolean> {
		// Route guards may reaffirm access while navigating inside an open Vault. Once
		// full initialization has verified policy, restoring and publishing again would
		// turn a read-only navigation into an account-state transition. Local-only boot
		// restoration is deliberately excluded because it has not verified policy yet.
		if (this.initialized && this.isUnlocked(accountId)) {
			publication?.check();
			return true;
		}
		let restored = await this.restoreLocalSession(
			accountId,
			skipBiometric,
			publication,
		);
		if (restored)
			restored = await this.verifyUnlockPolicy(accountId, publication);
		publication?.check();
		this.lockState.set(accountId, restored ? "unlocked" : "locked");
		this.emit();
		return restored;
	}
}

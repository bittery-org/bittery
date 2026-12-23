/** Opaque selection identity; only its registry can capture or validate it. */
declare const selectionScope: unique symbol;
export interface WebVaultCapabilityScope {
	readonly [selectionScope]: true;
}
type Capture = {
	owner: object;
	accountId: string;
	accountEpoch: number;
	vaultId?: string;
};

/** Remembers for which Account and Vault something was selected, until that Account ends. */
export class WebVaultCapabilityScopes {
	readonly #captures = new WeakMap<WebVaultCapabilityScope, Capture>();
	readonly #accounts = new Map<string, number>();
	#owner = {};

	/** Account epochs occupy the registry's existing Account slot, retained until reset. */
	hasAccount(accountId: string): boolean {
		return this.#accounts.has(accountId);
	}
	capture(accountId: string, vaultId?: string): WebVaultCapabilityScope {
		if (!validId(accountId) || (vaultId !== undefined && !validId(vaultId)))
			throw new Error("Capability selection is invalid");
		if (!this.#accounts.has(accountId)) this.#accounts.set(accountId, 0);
		const scope = Object.freeze({}) as WebVaultCapabilityScope;
		this.#captures.set(scope, {
			owner: this.#owner,
			accountId,
			accountEpoch: this.#accounts.get(accountId) ?? 0,
			vaultId,
		});
		return scope;
	}
	matches(
		scope: WebVaultCapabilityScope,
		accountId: string,
		vaultId?: string,
	): boolean {
		const captured = this.#captures.get(scope);
		return (
			captured !== undefined &&
			captured.owner === this.#owner &&
			captured.accountId === accountId &&
			captured.vaultId === vaultId &&
			captured.accountEpoch === (this.#accounts.get(accountId) ?? 0)
		);
	}
	invalidateAccount(accountId: string): void {
		if (!validId(accountId))
			throw new Error("Capability Account identity is invalid");
		const epoch = this.#accounts.get(accountId);
		if (epoch !== undefined) this.#accounts.set(accountId, epoch + 1);
	}
	reset(): void {
		this.#owner = {};
		this.#accounts.clear();
	}
}
function validId(value: string): boolean {
	return typeof value === "string" && /^[A-Za-z0-9._~-]{1,128}$/.test(value);
}

import type { VaultFace } from "./save-messages";

/** Its sign, and a quiet one for a Vault that is not here yet. */
export const faceOf = (vault: Partial<VaultFace> | undefined): VaultFace => ({
	color: vault?.color ?? "gray",
	icon: vault?.icon ?? null,
	imageUrl: vault?.imageUrl ?? null,
});

/** Waits until a store has something to say. */
export function ready<Snapshot, Value>(
	store: {
		subscribe(listener: () => void): () => void;
		getSnapshot(): Snapshot;
	},
	read: (snapshot: Snapshot) => Value | undefined,
): Promise<Value> {
	return new Promise((resolve) => {
		let stop: (() => void) | undefined;
		const look = () => {
			const value = read(store.getSnapshot());
			if (value === undefined) return false;
			resolve(value);
			stop?.();
			return true;
		};
		stop = store.subscribe(look);
		if (look()) stop();
	});
}

import type { RuntimeVaultOption } from "@bittery/client-runtime/presentation";
import { useSyncExternalStore } from "react";

/** A list of names that this Device keeps, and for as long as the page is open where storage is forbidden. */
class Remembered {
	#known: readonly string[] | null = null;
	#listeners = new Set<() => void>();

	constructor(private readonly place: string) {}

	read = (): readonly string[] => {
		if (this.#known) return this.#known;
		try {
			const stored: unknown = JSON.parse(
				localStorage.getItem(this.place) ?? "[]",
			);
			this.#known = Array.isArray(stored) ? stored.map(String) : [];
		} catch {
			this.#known = [];
		}
		return this.#known;
	};

	write(names: readonly string[]) {
		this.#known = names;
		try {
			localStorage.setItem(this.place, JSON.stringify(names));
		} catch {
			// It holds until the page is loaded again.
		}
		for (const listener of this.#listeners) listener();
	}

	subscribe = (listener: () => void) => {
		this.#listeners.add(listener);
		return () => {
			this.#listeners.delete(listener);
		};
	};
}

const none: readonly string[] = [];
const refusedKeys = new Remembered("bittery_refused_vault_keys");
const hiddenWishes = new Remembered("bittery_hidden_wishes");
const knownMembers = new Remembered("bittery_known_members");

/**
 * New keys of which somebody has said that nobody they know made them. This Device remembers it, so that
 * the question does not start from the beginning. Core saves nothing with such a key either way.
 */
export function useRefusedKeys() {
	const refused = useSyncExternalStore(
		refusedKeys.subscribe,
		refusedKeys.read,
		() => none,
	);
	return {
		isRefused: (keyId: string) => refused.includes(keyId),
		refuse: (keyId: string) =>
			refusedKeys.write([...refused.filter((each) => each !== keyId), keyId]),
		accept: (keyId: string) =>
			refusedKeys.write(refused.filter((each) => each !== keyId)),
	};
}

/** Who waits for which Vault, as far as somebody does not want to see it on the first page any more. */
export function useHiddenWishes() {
	const hidden = useSyncExternalStore(
		hiddenWishes.subscribe,
		hiddenWishes.read,
		() => none,
	);
	return {
		isHidden: (wish: string) => hidden.includes(wish),
		hide: (wishes: readonly string[]) =>
			hiddenWishes.write([...new Set([...hidden, ...wishes])]),
	};
}

type VaultWithMembers = Pick<RuntimeVaultOption, "id" | "members">;

/**
 * Somebody came into a Vault while its key was to be replaced. The new key would go to them as well, so
 * whoever replaces it has to see them first. Until then this Device remembers who was in the list before.
 */
export function useStrangers() {
	const known = useSyncExternalStore(
		knownMembers.subscribe,
		knownMembers.read,
		() => none,
	);
	const isOf = (vaultId: string) => (each: string) =>
		each.startsWith(`${vaultId}/`);
	return {
		/** Only a Vault that still needs its new key can have some. */
		strangersIn: ({
			id,
			members,
			needsNewKey,
		}: VaultWithMembers & Pick<RuntimeVaultOption, "needsNewKey">) =>
			needsNewKey && known.some(isOf(id))
				? members.filter(({ userId }) => !known.includes(`${id}/${userId}`))
				: [],
		/** These people were in the list when somebody decided to replace the key. */
		rememberKnown: (vaults: readonly VaultWithMembers[]) => {
			const ids = vaults.map(({ id }) => id);
			knownMembers.write([
				...knownMembers
					.read()
					.filter((each) => !ids.some((id) => isOf(id)(each))),
				...vaults.flatMap(({ id, members }) =>
					members.map(({ userId }) => `${id}/${userId}`),
				),
			]);
		},
		/** The person has looked at the list. */
		acceptStrangers: (vaultId: string) =>
			knownMembers.write(
				knownMembers.read().filter((each) => !isOf(vaultId)(each)),
			),
	};
}

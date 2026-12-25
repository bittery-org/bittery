import type { RuntimeVaultOption } from "@bittery/client-runtime/presentation";
import { useRuntimeSession } from "@bittery/client-runtime/react";
import { AccountNotes, useAccountNotes } from "../start/account-notes";

const refusedKeys = new AccountNotes<string>("refused_vault_keys");
const hiddenWishes = new AccountNotes<string>("hidden_wishes");
const knownMembers = new AccountNotes<string>("known_members");

/** The notes about the Account on the page, and how to change them. */
function useNotes(notes: AccountNotes<string>) {
	const { accountId } = useRuntimeSession();
	return {
		noted: useAccountNotes(notes, accountId),
		note: (change: (now: readonly string[]) => readonly string[]) => {
			if (accountId !== null)
				notes.write(accountId, change(notes.of(accountId)));
		},
	};
}

/**
 * New keys of which somebody has said that nobody they know made them. This Device remembers it, so that
 * the question does not start from the beginning. Core saves nothing with such a key either way.
 */
export function useRefusedKeys() {
	const { noted, note } = useNotes(refusedKeys);
	return {
		isRefused: (keyId: string) => noted.includes(keyId),
		refuse: (keyId: string) =>
			note((now) => [...now.filter((each) => each !== keyId), keyId]),
		accept: (keyId: string) =>
			note((now) => now.filter((each) => each !== keyId)),
	};
}

/** Who waits for which Vault, as far as somebody does not want to see it on the first page any more. */
export function useHiddenWishes() {
	const { noted, note } = useNotes(hiddenWishes);
	return {
		isHidden: (wish: string) => noted.includes(wish),
		hide: (wishes: readonly string[]) =>
			note((now) => [...new Set([...now, ...wishes])]),
	};
}

type VaultWithMembers = Pick<RuntimeVaultOption, "id" | "members">;

/**
 * Somebody came into a Vault while its key was to be replaced. The new key would go to them as well, so
 * whoever replaces it has to see them first. Until then this Device remembers who was in the list before.
 */
export function useStrangers() {
	const { noted: known, note } = useNotes(knownMembers);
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
			note((now) => [
				...now.filter((each) => !ids.some((id) => isOf(id)(each))),
				...vaults.flatMap(({ id, members }) =>
					members.map(({ userId }) => `${id}/${userId}`),
				),
			]);
		},
		/** The person has looked at the list. */
		acceptStrangers: (vaultId: string) =>
			note((now) => now.filter((each) => !isOf(vaultId)(each))),
	};
}

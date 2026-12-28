import { useRuntimeSession } from "@bittery/client-runtime/react";
import { AccountNotes, useAccountNotes } from "../start/account-notes";

const refusedKeys = new AccountNotes<string>("refused_vault_keys");
const hiddenWishes = new AccountNotes<string>("hidden_wishes");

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

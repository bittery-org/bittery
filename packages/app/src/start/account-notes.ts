import type { AccountStatus } from "@bittery/client-runtime/protocol";
import { useRuntimeSession } from "@bittery/client-runtime/react";
import { useEffect, useSyncExternalStore } from "react";

/**
 * What this Device remembers about one Account beside Core: ids and numbers, never what stands in an Item.
 * It goes when the Account is signed out. Where the browser forbids storage, it holds until the page is
 * loaded again.
 */
export class AccountNotes<Entry> {
	static readonly every: AccountNotes<unknown>[] = [];
	readonly #prefix: string;
	readonly #none: readonly Entry[] = [];
	readonly #listeners = new Set<() => void>();
	/** What was read last. It is the same list again as long as nobody has changed it. */
	readonly #read = new Map<string, { text: string | null; entries: Entry[] }>();
	/** Holds what the browser does not. */
	readonly #unstored = new Map<string, string>();

	constructor(name: string) {
		this.#prefix = `bittery_${name}_`;
		AccountNotes.every.push(this as AccountNotes<unknown>);
	}

	of(accountId: string | null): readonly Entry[] {
		if (accountId === null) return this.#none;
		const text = this.#textOf(accountId);
		const last = this.#read.get(accountId);
		if (last?.text === text) return last.entries;
		let entries: Entry[] = [];
		try {
			const stored: unknown = JSON.parse(text ?? "[]");
			if (Array.isArray(stored)) entries = stored;
		} catch {
			// Somebody else wrote it. It counts as nothing.
		}
		this.#read.set(accountId, { text, entries });
		return entries;
	}

	write(accountId: string, entries: readonly Entry[]) {
		const text = JSON.stringify(entries);
		this.#unstored.delete(accountId);
		try {
			if (entries.length === 0)
				localStorage.removeItem(this.#prefix + accountId);
			else localStorage.setItem(this.#prefix + accountId, text);
		} catch {
			this.#unstored.set(accountId, text);
		}
		this.#announce();
	}

	forgetExceptOf(accountIds: readonly string[]) {
		for (const accountId of this.#unstored.keys())
			if (!accountIds.includes(accountId)) this.#unstored.delete(accountId);
		try {
			for (const place of Object.keys(localStorage))
				if (
					place.startsWith(this.#prefix) &&
					!accountIds.includes(place.slice(this.#prefix.length))
				)
					localStorage.removeItem(place);
		} catch {
			// There is nothing.
		}
		this.#announce();
	}

	readonly subscribe = (listener: () => void) => {
		this.#listeners.add(listener);
		// Another tab has written.
		window.addEventListener("storage", listener);
		return () => {
			this.#listeners.delete(listener);
			window.removeEventListener("storage", listener);
		};
	};

	#announce() {
		for (const listener of this.#listeners) listener();
	}

	#textOf(accountId: string): string | null {
		const unstored = this.#unstored.get(accountId);
		if (unstored !== undefined) return unstored;
		try {
			return localStorage.getItem(this.#prefix + accountId);
		} catch {
			return null;
		}
	}
}

/** The notes about one Account, for a component that follows them. */
export const useAccountNotes = <Entry>(
	notes: AccountNotes<Entry>,
	accountId: string | null,
): readonly Entry[] =>
	useSyncExternalStore(
		notes.subscribe,
		() => notes.of(accountId),
		() => notes.of(null),
	);

export function forgetNotesExceptOf(accountIds: readonly string[]) {
	for (const notes of AccountNotes.every) notes.forgetExceptOf(accountIds);
}

/**
 * The Accounts that keep their notes. Signing out deletes what Core has accepted but not sent, so whoever
 * went on with an import after it would leave out Items that are nowhere.
 */
export const accountsWithTheirWork = (
	accounts: readonly Pick<AccountStatus, "accountId" | "access">[],
) =>
	accounts
		.filter(({ access }) => access !== "signedOut")
		.map(({ accountId }) => accountId);

/**
 * An Account can leave or be signed out in many ways, also in another tab. All of them end here, before
 * somebody can sign in again. A page of a stranger must not call it, because it starts the Runtime.
 */
export function useForgottenNotes() {
	const { accounts, state } = useRuntimeSession();
	const isKnown = state !== "loading" && state !== "unavailable";
	const here = accountsWithTheirWork(accounts).join(" ");
	useEffect(() => {
		if (isKnown) forgetNotesExceptOf(here.split(" "));
	}, [isKnown, here]);
}

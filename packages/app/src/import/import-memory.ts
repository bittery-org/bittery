import type { AccountStatus } from "@bittery/client-runtime/protocol";
import { useRuntimeSession } from "@bittery/client-runtime/react";
import { useEffect, useMemo, useSyncExternalStore } from "react";

/** How far one Vault of the file is. */
export interface PartMark {
	vaultId: string | null;
	/** So many of its Items Core has accepted, or cannot save. */
	next: number;
	/** So many of these did not come along. */
	missing: number;
	/** The short form goes from its titles to the Vault. */
	isTidied: boolean;
	/** Core knows the Vault and its short form. */
	isReady: boolean;
}

/** Items that go to Core right now. If the page closes, only Core knows whether it has them. */
export interface SentItems {
	/** Which part they belong to. */
	part: number;
	count: number;
	/** The imports that Core knew before. One more means that it has these too. */
	knownIds: readonly string[];
}

/** An import that is not done yet. */
export interface BegunImport {
	/** Of the file. Whoever chooses the same one again goes on. */
	hash: string;
	/** All its Items. */
	total: number;
	/** In the order of the file. */
	parts: readonly PartMark[];
	sent?: SentItems;
}

const PLACE = "bittery_begun_imports_";
const listeners = new Set<() => void>();

const parse = (stored: string | null): BegunImport[] => {
	try {
		const begun: unknown = JSON.parse(stored ?? "[]");
		return Array.isArray(begun) ? begun : [];
	} catch {
		return [];
	}
};

/** Without storage an import works too, but it cannot go on after the page was closed. */
function stored(accountId: string | null): string | null {
	try {
		return localStorage.getItem(PLACE + accountId);
	} catch {
		return null;
	}
}

function write(accountId: string, begun: readonly BegunImport[]) {
	try {
		if (begun.length === 0) localStorage.removeItem(PLACE + accountId);
		else localStorage.setItem(PLACE + accountId, JSON.stringify(begun));
	} catch {
		// See above.
	}
	for (const listener of listeners) listener();
}

export const begunImports = (accountId: string) => parse(stored(accountId));

const others = (accountId: string, hash: string) =>
	begunImports(accountId).filter((begun) => begun.hash !== hash);

/**
 * This Device remembers how far an import is, so that nothing comes twice. It keeps the hash of the file,
 * ids and numbers, and nothing that stands in the file.
 */
export const rememberImport = (accountId: string, begun: BegunImport) =>
	write(accountId, [...others(accountId, begun.hash), begun]);

/** The import is done, or somebody does not want to go on with it. */
export const forgetImport = (accountId: string, hash: string) =>
	write(accountId, others(accountId, hash));

/** Forgets the imports of every other Account. */
export function forgetImportsExceptOf(accountIds: readonly string[]) {
	try {
		for (const place of Object.keys(localStorage))
			if (
				place.startsWith(PLACE) &&
				!accountIds.includes(place.slice(PLACE.length))
			)
				localStorage.removeItem(place);
	} catch {
		// There is nothing.
	}
	for (const listener of listeners) listener();
}

/**
 * The Accounts whose imports can go on. Signing out deletes what Core has accepted but not sent, so
 * whoever went on after it would leave out Items that are nowhere.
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
export function useForgottenImports() {
	const { accounts, state } = useRuntimeSession();
	const isKnown = state !== "loading" && state !== "unavailable";
	const here = accountsWithTheirWork(accounts).join(" ");
	useEffect(() => {
		if (isKnown) forgetImportsExceptOf(here.split(" "));
	}, [isKnown, here]);
}

export function useBegunImports(
	accountId: string | null,
): readonly BegunImport[] {
	const text = useSyncExternalStore(
		(listener) => {
			listeners.add(listener);
			return () => {
				listeners.delete(listener);
			};
		},
		() => stored(accountId),
		() => null,
	);
	return useMemo(() => parse(text), [text]);
}

export async function hashOf(file: File): Promise<string> {
	const hash = await crypto.subtle.digest("SHA-256", await file.arrayBuffer());
	return Array.from(new Uint8Array(hash), (byte) =>
		byte.toString(16).padStart(2, "0"),
	).join("");
}

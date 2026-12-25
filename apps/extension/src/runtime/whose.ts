import type { RuntimeSessionSnapshot } from "@bittery/client-runtime/client";

type Accounts = RuntimeSessionSnapshot["accounts"];

/** The Account of each entry that otherwise looks like another one, so that somebody can choose. */
export function whoseOf<Entry extends { accountId: string }>(
	accounts: Accounts,
	entries: readonly Entry[],
	looks: (entry: Entry) => string,
): (string | null)[] {
	const seen = entries.map(looks);
	const nameOf = (accountId: string) => {
		const identity = accounts.find(
			(it) => it.accountId === accountId,
		)?.displayIdentity;
		if (!identity) return null;
		const { email, serverUrl } = identity;
		const hasTwin = accounts.some(
			(it) => it.accountId !== accountId && it.displayIdentity?.email === email,
		);
		return hasTwin ? `${email} · ${new URL(serverUrl).host}` : email;
	};
	return entries.map(({ accountId }, at) =>
		seen.some((it, other) => other !== at && it === seen[at])
			? nameOf(accountId)
			: null,
	);
}

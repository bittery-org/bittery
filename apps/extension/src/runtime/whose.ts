import type { RuntimeSessionSnapshot } from "@bittery/client-runtime/client";

/** Distinguish Accounts without asking Desktop for a Server address. */
export function accountLabel(
	accounts: readonly { accountId: string; label?: string | null }[],
	id: string,
) {
	const name = accounts.find((a) => a.accountId === id)?.label;
	const same = accounts.filter((a) => a.label === name);
	return same.length > 1
		? `${name ?? ""} · ${same.findIndex((a) => a.accountId === id) + 1}`
		: name;
}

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
		if (!hasTwin) return email;
		const host = URL.parse(serverUrl)?.host;
		return host
			? `${email} · ${host}`
			: `${email} · ${accounts.findIndex((it) => it.accountId === accountId) + 1}`;
	};
	return entries.map(({ accountId }, at) =>
		seen.some((it, other) => other !== at && it === seen[at])
			? nameOf(accountId)
			: null,
	);
}

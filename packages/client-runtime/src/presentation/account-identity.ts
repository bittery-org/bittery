import type { AccountDisplayIdentity } from "../../generated/runtime-protocol/contract";
import type { RuntimeSessionSnapshot } from "../client";

/**
 * The display identity the Runtime publishes for the host's active Account, whatever its
 * access. For flows that name a locked or signed-out Account (Quick Unlock, deletion);
 * anything that renders who is signed in uses {@link deriveAccountIdentity}.
 */
export function deriveActiveAccountDisplayIdentity(
	session: RuntimeSessionSnapshot,
): AccountDisplayIdentity | null {
	if (session.accountId === null) return null;
	return (
		session.accounts.find((account) => account.accountId === session.accountId)
			?.displayIdentity ?? null
	);
}

/**
 * The identity a host renders for the unlocked active Account: name, email, Team name and
 * avatar, and Secret Key hint. It is the Runtime's local `displayIdentity`, so it renders
 * offline and needs no Server read. `null` while no Account is unlocked.
 */
export function deriveAccountIdentity(
	session: RuntimeSessionSnapshot,
): AccountDisplayIdentity | null {
	return session.state === "unlocked"
		? deriveActiveAccountDisplayIdentity(session)
		: null;
}

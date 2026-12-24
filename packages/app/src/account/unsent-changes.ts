import { useRuntimeSession } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";

/**
 * What a sign-out here loses, or nothing: changes that the Server does not have yet, and those it refused
 * and nobody has decided about.
 */
export function useLostWithSignOut(): string | null {
	const { m } = useI18n();
	const { accountId, accounts, unsentChanges } = useRuntimeSession();
	const account = accounts.find((each) => each.accountId === accountId);
	const count = unsentChanges + (account?.unsavedChanges ?? 0);
	if (count === 0) return null;
	return count === 1 ? m.sign_out_loses_one() : m.sign_out_loses({ count });
}

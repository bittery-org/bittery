import type { RuntimeClient } from "@bittery/client-runtime/client";
import type { m as messages } from "@bittery/i18n/paraglide/messages";
import { toast } from "@bittery/ui";
import { labelOf } from "./other-accounts";

type Client = Pick<RuntimeClient, "session" | "quickUnlockAccounts">;

/**
 * The Accounts that have refused the master password of another one, until the app starts again. Trying
 * it takes Core a moment for each of them, so nobody tries it a second time on its own.
 */
const refused = new Set<string>();

/** Opens the other Accounts of this Device that have the same master password. */
export async function openOthers(
	client: Client,
	accountId: string,
	masterPassword: string,
	m: typeof messages,
): Promise<void> {
	const accountIds = lockedOthers(client, accountId).filter(
		(id) => !refused.has(id),
	);
	if (accountIds.length > 0) {
		const answers = await client
			.quickUnlockAccounts({ accountIds, masterPassword })
			.catch(() => []);
		for (const { accountId, failure } of answers)
			if (failure === "CREDENTIALS_REJECTED") refused.add(accountId);
	}
	sayWhoIsLocked(client, accountId, m);
}

/** One password or one finger can open several. Nobody may believe that it was all of them. */
export function sayWhoIsLocked(
	client: Pick<Client, "session">,
	accountId: string,
	m: typeof messages,
): void {
	const locked = lockedOthers(client, accountId);
	if (locked.length === 0) return;
	const { accounts } = client.session().getSnapshot();
	const names = accounts
		.filter((account) => locked.includes(account.accountId))
		.map((account) => labelOf(account, accounts))
		.join(", ");
	toast(m.accounts_still_locked({ names }));
}

const lockedOthers = (client: Pick<Client, "session">, besidesId: string) =>
	client
		.session()
		.getSnapshot()
		.accounts.filter(
			({ accountId, access }) => accountId !== besidesId && access === "locked",
		)
		.map(({ accountId }) => accountId);

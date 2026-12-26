import type { RuntimeClient } from "@bittery/client-runtime/client";
import type { TeardownPhase } from "@bittery/client-runtime/protocol";
import type { m as messages } from "@bittery/i18n/paraglide/messages";

/** An Account that is not completely gone from this Device. */
export interface AccountLeftovers {
	/** A repeated removal has to mean this Account, also when another one has become active. */
	readonly accountId: string;
	/** What is left. Empty when Core refused, because nobody knows then. */
	readonly areas: readonly TeardownPhase[];
}

/** Removes the Account from this Device. `null` means that nothing of it is left. */
export async function removeAccountFromDevice(
	client: Pick<RuntimeClient, "removeAccount" | "selectAccount" | "session">,
	accountId: string,
): Promise<AccountLeftovers | null> {
	try {
		const { status, failures } = await client.removeAccount(accountId);
		if (status !== "complete") return { accountId, areas: failures };
		client.selectAccount(nextAccount(client, accountId));
		return null;
	} catch {
		return { accountId, areas: [] };
	}
}

/** Who is there when this Account has gone: first somebody whose Account is open. */
function nextAccount(
	client: Pick<RuntimeClient, "session">,
	leftId: string,
): string | null {
	const others = client
		.session()
		.getSnapshot()
		.accounts.filter(({ accountId }) => accountId !== leftId);
	for (const access of ["unlocked", "locked"] as const) {
		const next = others.find((account) => account.access === access);
		if (next) return next.accountId;
	}
	return null;
}

export function leftoverLabel(area: TeardownPhase, m: typeof messages): string {
	switch (area) {
		case "replica":
			return m.teardown_area_replica();
		case "platformStorage":
			return m.teardown_area_platform_storage();
	}
}

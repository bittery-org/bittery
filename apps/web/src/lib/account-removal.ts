import type { RuntimeClient } from "@bittery/client-runtime/client";
import type { TeardownPhase } from "@bittery/client-runtime/protocol";
import type { useI18n } from "@/providers/i18n-provider";

/** An Account that is not completely gone from this Device. */
export interface AccountLeftovers {
	/** A repeated removal has to mean this Account, also when another one has become active. */
	readonly accountId: string;
	/** What is left. Empty when Core refused, because nobody knows then. */
	readonly areas: readonly TeardownPhase[];
}

/** Removes the Account from this Device. `null` means that nothing of it is left. */
export async function removeAccountFromDevice(
	client: Pick<RuntimeClient, "removeAccount" | "selectAccount">,
	accountId: string,
): Promise<AccountLeftovers | null> {
	try {
		const { status, failures } = await client.removeAccount(accountId);
		if (status !== "complete") return { accountId, areas: failures };
		client.selectAccount(null);
		return null;
	} catch {
		return { accountId, areas: [] };
	}
}

export function leftoverLabel(
	area: TeardownPhase,
	m: ReturnType<typeof useI18n>["m"],
): string {
	switch (area) {
		case "replica":
			return m.teardown_area_replica();
		case "platformStorage":
			return m.teardown_area_platform_storage();
		case "hostCleanup":
			return m.teardown_area_host_cleanup();
	}
}

import type { RuntimeClient } from "@bittery/client-runtime/client";

/**
 * Replaces the key of one Vault. Core names how many entries do not open, and goes on only after the
 * person has agreed to leave them behind. Resolves to whether the Vault has its new key.
 */
export async function replaceVaultKey(
	client: Pick<RuntimeClient, "replaceVaultKey">,
	accountId: string,
	vaultId: string,
	leaveUnreadable: (count: number) => Promise<boolean>,
): Promise<boolean> {
	let acceptedUnreadable = 0;
	for (;;) {
		const answer = await client.replaceVaultKey({
			accountId,
			vaultId,
			acceptedUnreadable,
		});
		if (answer.type === "vaultKeyReplaced") return true;
		if (!(await leaveUnreadable(answer.count))) return false;
		acceptedUnreadable = answer.count;
	}
}

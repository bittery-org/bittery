import type { RuntimeClient } from "@bittery/client-runtime/client";
import type { VerifiedRecipientGesture } from "./recipient-key-verification";

interface Verification {
	run<T>(
		task: (gesture: VerifiedRecipientGesture) => Promise<T>,
		ownerSignal?: AbortSignal,
	): Promise<T>;
}

/**
 * Replaces the key of one Vault. Core names the Members it may not wrap the new key for yet,
 * the person verifies each of them, and Core starts over. Cancelling a verification ends it.
 */
export function replaceVaultKey(
	client: Pick<RuntimeClient, "replaceVaultKey">,
	verification: Verification,
	vaultId: string,
	labelOf: (userId: string) => string | undefined,
	signal?: AbortSignal,
): Promise<void> {
	return verification.run(async (gesture) => {
		for (;;) {
			const answer = await client.replaceVaultKey(
				{ accountId: gesture.accountId, vaultId },
				{ signal: gesture.signal },
			);
			if (answer.type === "vaultKeyReplaced") return;
			for (const member of answer.members)
				await gesture.approvedKey({
					recipientUserId: member.userId,
					publicKey: member.publicKey,
					label: labelOf(member.userId),
				});
		}
	}, signal);
}

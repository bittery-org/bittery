import type { RuntimeClient } from "@bittery/client-runtime/client";
import type { VerifiedRecipientGesture } from "./recipient-key-verification";

interface Verification {
	run<T>(task: (gesture: VerifiedRecipientGesture) => Promise<T>): Promise<T>;
}

/**
 * Replaces the key of one Vault. Core names the Members it may not wrap the new key for yet,
 * the person verifies each of them, and Core starts over. Cancelling a verification ends it.
 *
 * Core also names how many entries do not open. It goes on only after the person has agreed to
 * leave them behind. Resolves to whether the Vault has its new key.
 */
export function replaceVaultKey(
	client: Pick<RuntimeClient, "replaceVaultKey">,
	verification: Verification,
	vaultId: string,
	labelOf: (userId: string) => string | undefined,
	leaveUnreadable: (count: number) => Promise<boolean>,
): Promise<boolean> {
	return verification.run(async (gesture) => {
		let acceptedUnreadable = 0;
		for (;;) {
			const answer = await client.replaceVaultKey(
				{ accountId: gesture.accountId, vaultId, acceptedUnreadable },
				{ signal: gesture.signal },
			);
			if (answer.type === "vaultKeyReplaced") return true;
			if (answer.type === "vaultKeyLeavesUnreadable") {
				if (!(await leaveUnreadable(answer.count))) return false;
				acceptedUnreadable = answer.count;
				continue;
			}
			for (const member of answer.members)
				await gesture.approvedKey({
					recipientUserId: member.userId,
					publicKey: member.publicKey,
					label: labelOf(member.userId),
				});
		}
	});
}

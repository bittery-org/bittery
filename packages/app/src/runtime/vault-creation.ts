import type { RuntimeClient } from "@bittery/client-runtime/client";
import {
	RuntimeOperationRejected,
	waitForRuntimeOperation,
} from "./runtime-import-progress";

/**
 * What became of an accepted Vault. Its picture is a separate online request that needs the Vault
 * to exist, so the Vault stays when only the picture fails.
 */
export async function finishVaultCreation(
	runtime: RuntimeClient,
	vault: { accountId: string; vaultId: string; operationId: string },
	picture: File | undefined,
	signal = AbortSignal.timeout(30_000),
): Promise<"created" | "withoutPicture" | "rejected"> {
	const { accountId, vaultId, operationId } = vault;
	try {
		await waitForRuntimeOperation(runtime, accountId, operationId, signal);
		if (picture)
			await runtime.setVaultImage({ accountId, vaultId, file: picture });
		return "created";
	} catch (error) {
		if (error instanceof RuntimeOperationRejected) return "rejected";
		return picture ? "withoutPicture" : "created";
	}
}

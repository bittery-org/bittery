import {
	useRuntimeOperations,
	useRuntimeSession,
} from "@bittery/client-runtime/react";
import { toast } from "@bittery/ui";
import { useEffect, useRef } from "react";
import { useI18n } from "@/providers/i18n-provider";

/**
 * Says so when the Server refuses the rename or deletion of a Vault.
 *
 * Both are accepted on this Device first and may be sent much later, when the person is on another
 * page. Core keeps answered Operations, so only one that was still open here counts as news.
 */
export function useRefusedVaultChanges() {
	const session = useRuntimeSession();
	const { m } = useI18n();
	const operations = useRuntimeOperations(
		session.state === "unlocked" ? session.accountId : null,
	);
	const open = useRef(new Set<string>());

	useEffect(() => {
		if (operations.state !== "ready") return;
		for (const { operationId, kind, resolution } of operations.value
			.operations) {
			if (kind !== "updateVault" && kind !== "deleteVault") continue;
			if (resolution === "pending") open.current.add(operationId);
			else if (open.current.delete(operationId) && resolution === "rejected")
				toast.error(
					kind === "updateVault"
						? m.vaults_refused_update()
						: m.vaults_refused_delete(),
				);
		}
	}, [operations, m]);
}

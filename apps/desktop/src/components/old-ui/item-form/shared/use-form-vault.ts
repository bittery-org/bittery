import type { VaultOption } from "@bittery/client-runtime/presentation";
import { useState } from "react";

export function useFormVault(
	vaults: VaultOption[] = [],
	selectedVaultId?: string,
) {
	const [currentVaultId, setCurrentVaultId] = useState<string>(
		selectedVaultId || vaults[0]?.id || "",
	);

	return {
		currentVaultId,
		setCurrentVaultId,
	};
}

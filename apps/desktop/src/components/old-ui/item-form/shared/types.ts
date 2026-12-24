import type { VaultOption } from "@bittery/client-runtime/presentation";
import type { ReactNode } from "react";

export interface BaseFormProps {
	onCancel: () => void;
	submitLabel?: string;
	cancelLabel?: string;
	isSubmitting?: boolean;
	vaults?: VaultOption[];
	selectedVaultId?: string;
	/** Stands below everything else and is the same in every category. */
	tagsField?: ReactNode;
}

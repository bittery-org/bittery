import type { VaultOption } from "@bittery/client-runtime/presentation";

export interface BaseFormProps {
	onCancel: () => void;
	submitLabel?: string;
	cancelLabel?: string;
	isSubmitting?: boolean;
	vaults?: VaultOption[];
	selectedVaultId?: string;
}

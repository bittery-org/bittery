import { errorText } from "@bittery/client-runtime/presentation";
import { useI18n } from "@bittery/i18n/react";
import { Question, toast } from "@bittery/ui";
import { useState } from "react";

interface DeleteVaultDialogProps {
	open: boolean;
	onOpenChange: (open: boolean) => void;
	vault: { id: string; name: string } | null;
	onConfirm: (vaultId: string) => Promise<void>;
}

/** Asks before a Vault is gone for everybody. */
export function DeleteVaultDialog({
	open,
	onOpenChange,
	vault,
	onConfirm,
}: DeleteVaultDialogProps) {
	const { m } = useI18n();
	const [isDeleting, setIsDeleting] = useState(false);

	const handleDelete = async () => {
		if (!vault) return;

		setIsDeleting(true);
		try {
			await onConfirm(vault.id);
			onOpenChange(false);
		} catch (error) {
			toast.error(errorText(error));
		} finally {
			setIsDeleting(false);
		}
	};

	return (
		<Question
			open={open}
			onOpenChange={onOpenChange}
			title={m.vaults_delete_dialog_title()}
			description={m.vaults_delete_dialog_description({
				vaultName: vault?.name ?? "",
			})}
			cancelLabel={m.vaults_delete_dialog_action_cancel()}
			confirmLabel={m.vaults_delete_dialog_action_confirm()}
			onConfirm={handleDelete}
			busy={isDeleting && m.vaults_delete_dialog_action_deleting()}
			isDangerous
			testId="delete-vault-dialog"
			cancelTestId="delete-vault-cancel-button"
			confirmTestId="delete-vault-confirm-button"
		/>
	);
}

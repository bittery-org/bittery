import {
	errorText,
	isCancelled,
	type RuntimeVaultOption,
} from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { DialogContent, DialogHeader, DialogTitle } from "@bittery/ui";
import { useToast } from "../frame/messages";
import { vaultDialogLook } from "./new-vault-dialog";
import { type VaultDraft, VaultForm } from "./vault-form";

/** Changes what a Vault is called and how it looks. */
export function EditVaultDialog({
	vault,
	onClose,
}: {
	vault: RuntimeVaultOption;
	onClose: () => void;
}) {
	const { m } = useI18n();
	const toast = useToast();
	const runtime = useRuntimeClient();
	const { accountId, id: vaultId } = vault;
	const start: VaultDraft = {
		name: vault.name,
		color: vault.color,
		icon: vault.icon ?? "folder",
		shortForm: vault.shortForm ?? "",
		picture: vault.imageUrl ?? null,
	};
	const save = async ({
		name,
		color,
		icon,
		shortForm,
		picture,
	}: VaultDraft) => {
		const isNewPicture = picture instanceof File;
		try {
			// The picture needs the Server and may be refused. It goes first, so a refusal leaves the whole
			// Vault as it was. Everything else is durable work and may wait for a connection.
			if (isNewPicture || picture !== start.picture)
				await runtime.setVaultImage({
					accountId,
					vaultId,
					file: isNewPicture ? picture : null,
				});
			if (
				name !== start.name ||
				color !== start.color ||
				icon !== start.icon ||
				shortForm !== start.shortForm
			)
				await runtime.updateVault({
					accountId,
					vaultId,
					name: name === vault.name ? null : name,
					icon:
						icon === start.icon
							? { type: "unchanged" }
							: { type: "set", value: icon },
					color: color === start.color ? undefined : color,
					shortForm:
						shortForm === start.shortForm
							? { type: "unchanged" }
							: shortForm
								? { type: "set", value: shortForm }
								: { type: "clear" },
				});
			toast(m.item_changes_saved());
			onClose();
		} catch (error) {
			// Only a new picture can be refused for what it is.
			if (!isCancelled(error))
				toast.error(
					errorText(error, isNewPicture ? m.error_image_refused() : undefined),
				);
		}
	};
	return (
		<DialogContent
			className={vaultDialogLook}
			data-testid="edit-vault-dialog"
			initialFocus={() => document.getElementById("vault-name")}
		>
			<DialogHeader>
				<DialogTitle>{m.vault_edit()}</DialogTitle>
			</DialogHeader>
			<VaultForm
				start={start}
				vaultId={vaultId}
				saveLabel={m.save()}
				testId="vault-form"
				onSave={save}
				onCancel={onClose}
			/>
		</DialogContent>
	);
}

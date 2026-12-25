import {
	errorText,
	isCancelled,
	type RuntimeVaultOption,
} from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Question } from "@bittery/ui";
import { useNavigate } from "@tanstack/react-router";
import { useState } from "react";
import { useToast } from "../frame/messages";
import { useItems } from "../items/items-provider";

/** Asks before a Vault is gone for everybody, with everything in it. */
export function DeleteVaultQuestion({
	vault,
	people,
	isOpen,
	onClose,
}: {
	vault: RuntimeVaultOption;
	/** How many see it, if the Server says so. */
	people: number;
	isOpen: boolean;
	onClose: () => void;
}) {
	const { m } = useI18n();
	const toast = useToast();
	const runtime = useRuntimeClient();
	const navigate = useNavigate();
	const { items } = useItems();
	const [isDeleting, setIsDeleting] = useState(false);
	const count = items.filter(({ vaultId }) => vaultId === vault.id).length;
	const what =
		count === 0
			? m.vault_delete_empty()
			: count === 1
				? m.vault_delete_one()
				: m.vault_delete_many({ count });
	const run = async () => {
		setIsDeleting(true);
		try {
			await runtime.deleteVault({
				vaultId: vault.id,
				accountId: vault.accountId,
			});
			onClose();
			await navigate({ to: "/vaults" });
			toast(m.vault_deleted({ vault: vault.name }));
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
		} finally {
			setIsDeleting(false);
		}
	};
	return (
		<Question
			open={isOpen}
			onOpenChange={(open) => !open && onClose()}
			title={m.vault_delete_title({ vault: vault.name })}
			description={[
				people > 1
					? m.vault_delete_for_all({ what, count: people })
					: `${what}.`,
				m.cannot_be_undone(),
			].join(" ")}
			cancelLabel={m.cancel()}
			confirmLabel={m.vault_delete()}
			isDangerous
			staysOpen
			busy={isDeleting && m.vault_deleting()}
			testId="delete-vault-question"
			confirmTestId="delete-vault-confirm"
			onConfirm={() => void run()}
		/>
	);
}

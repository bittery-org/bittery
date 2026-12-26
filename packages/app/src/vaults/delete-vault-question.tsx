import { transportErrorCode } from "@bittery/client-runtime/client";
import {
	errorText,
	isCancelled,
	type RuntimeVaultOption,
} from "@bittery/client-runtime/presentation";
import { useRuntimeClient } from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { Question } from "@bittery/ui";
import { useNavigate } from "@tanstack/react-router";
import { useEffect, useEffectEvent, useState } from "react";
import { useToast } from "../frame/messages";
import { useItems } from "../items/items-provider";
import { peopleCount } from "./people";

/** Asks before a Vault is gone for everybody, with everything in it. */
export function DeleteVaultQuestion({
	vault,
	isOpen,
	wasRefused = false,
	onAccepted,
	onClose,
}: {
	vault: RuntimeVaultOption;
	isOpen: boolean;
	/** The Server has refused it once, because more was in the Vault by then. */
	wasRefused?: boolean;
	onAccepted?: () => void;
	onClose: () => void;
}) {
	const { m } = useI18n();
	const toast = useToast();
	const runtime = useRuntimeClient();
	const navigate = useNavigate();
	const [isDeleting, setIsDeleting] = useState(false);
	const [goes, setGoes] = useState<{ items: number; trashed: number }>();
	const [hasMore, setHasMore] = useState(false);
	const people = peopleCount(vault);
	const failed = useEffectEvent((error: unknown) => {
		if (!isCancelled(error)) toast.error(errorText(error));
		onClose();
	});
	const { accountId, id: vaultId } = vault;
	const shown = useItems();
	// biome-ignore lint/correctness/useExhaustiveDependencies: something may have come into the Vault
	useEffect(() => {
		if (!isOpen || isDeleting) return;
		let isAsking = true;
		runtime.countVaultItems({ accountId, vaultId }).then(
			(counted) => isAsking && setGoes(counted),
			(error) => isAsking && failed(error),
		);
		return () => {
			isAsking = false;
		};
	}, [runtime, accountId, vaultId, isOpen, isDeleting, shown]);
	// The next time nobody sees a number from before.
	if (!isOpen && goes) {
		setGoes(undefined);
		setHasMore(false);
	}
	const what = goes && whatGoes(m, goes);
	const isEmpty = goes?.items === 0 && goes.trashed === 0;
	const run = async () => {
		if (!goes) return;
		setIsDeleting(true);
		try {
			await runtime.deleteVault({
				vaultId: vault.id,
				accountId: vault.accountId,
				...goes,
			});
			onAccepted?.();
			onClose();
			await navigate({ to: "/vaults" });
			// It is noted here. The Server may only hear of it later, and can still refuse.
			toast(m.vault_will_be_deleted({ vault: vault.name }));
		} catch (error) {
			// The question counts again by itself.
			if (transportErrorCode(error) === "VAULT_HAS_CHANGED") setHasMore(true);
			else if (!isCancelled(error)) toast.error(errorText(error));
		} finally {
			setIsDeleting(false);
		}
	};
	return (
		<Question
			open={isOpen && what !== undefined}
			onOpenChange={(open) => !open && onClose()}
			title={m.vault_delete_title({ vault: vault.name })}
			description={[
				(hasMore || wasRefused) && m.error_vault_has_changed(),
				people > 1 && !isEmpty
					? m.vault_delete_for_all({ what: what ?? "", count: people })
					: `${what}.`,
				m.cannot_be_undone(),
			]
				.filter(Boolean)
				.join(" ")}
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

/** What nobody sees in the list goes too: what lies in the Trash, and what does not open here. */
function whatGoes(
	m: ReturnType<typeof useI18n>["m"],
	{ items, trashed }: { items: number; trashed: number },
): string {
	const count = items + trashed;
	if (count === 0) return m.vault_delete_empty();
	if (items === 0)
		return trashed === 1
			? m.vault_delete_only_trash_one()
			: m.vault_delete_only_trash({ trashed });
	if (trashed > 0) return m.vault_delete_with_trash({ count, trashed });
	return count === 1 ? m.vault_delete_one() : m.vault_delete_many({ count });
}

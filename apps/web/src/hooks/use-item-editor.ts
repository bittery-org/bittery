import type { RuntimeItemEdit } from "@bittery/client-runtime/client";
import {
	type RuntimeListItem,
	unsavedReason,
} from "@bittery/client-runtime/presentation";
import {
	useAccountPresentationState,
	useRuntimeItemsView,
} from "@bittery/client-runtime/react";
import type { DecryptedItemData } from "@bittery/shared/types";
import { toast } from "@bittery/ui";
import { useUpdateItem } from "@/hooks/use-runtime-item-mutations";
import { useI18n } from "@/providers/i18n-provider";

/** Says how an edit ended. One that was not saved is in the list, with everything the person typed. */
export function reportItemEdit(
	edit: RuntimeItemEdit,
	saved: string,
	notSaved: string,
): void {
	if (edit.type === "accepted") toast.success(saved);
	else
		toast.error(notSaved, { description: unsavedReason(edit.rejectionCode) });
}

/**
 * The edit form of a page. It keeps the Item as it was when the form opened, because what the person
 * types belongs to that, whatever happens to the Item meanwhile. It closes with its Account and when
 * its Vault is not visible any more.
 */
export function useItemEditor(accountId: string | null) {
	const { m } = useI18n();
	const { vaults } = useRuntimeItemsView();
	const updateItem = useUpdateItem();
	const [opened, setOpened] =
		useAccountPresentationState<RuntimeListItem>(accountId);
	const isVisible = vaults.some((vault) => vault.id === opened?.vaultId);
	const item = isVisible ? opened : null;

	return {
		item,
		open: setOpened,
		close: () => setOpened(null),
		isSubmitting: updateItem.isPending,
		async submit(data: DecryptedItemData) {
			if (!item) return;
			const edit = await updateItem.mutateAsync({
				item: item.projection,
				data,
			});
			setOpened(null);
			reportItemEdit(
				edit,
				m.vaults_detail_toast_item_updated(),
				m.unsaved_status(),
			);
		},
	};
}

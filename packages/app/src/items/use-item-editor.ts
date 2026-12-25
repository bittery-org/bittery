import type { RuntimeItemEdit } from "@bittery/client-runtime/client";
import { unsavedReason } from "@bittery/client-runtime/presentation";
import {
	useAccountPresentationState,
	useRuntimeItemsView,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { toast } from "@bittery/ui";
import { useRuntimeItemAttachments } from "../runtime/use-runtime-item-attachments";
import {
	useCheckItem,
	useUpdateItem,
} from "../runtime/use-runtime-item-mutations";
import type { FileProgress, ItemChange } from "./entry/use-entry-form";
import type { Item } from "./items-provider";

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
 * The form of an Item. It keeps the Item as it was when the form opened, because what the person types
 * belongs to that, whatever happens to the Item meanwhile. It closes with its Account and when its
 * Vault is not visible any more.
 */
export function useItemEditor(accountId: string | null) {
	const { m } = useI18n();
	const { vaults } = useRuntimeItemsView();
	const updateItem = useUpdateItem();
	const checkItem = useCheckItem();
	const [opened, setOpened] = useAccountPresentationState<Item>(accountId);
	const isVisible = vaults.some((vault) => vault.id === opened?.vaultId);
	const item = isVisible ? opened : null;
	const files = useRuntimeItemAttachments(item);

	return {
		item,
		open: setOpened,
		close: () => setOpened(null),
		/**
		 * Files need the Server, the rest does not, and Core changes no file while an edit of the Item waits
		 * to be sent. So they go first. If one is refused, the form stays and knows what is done already.
		 * Answers whether the Item has the change now.
		 */
		async submit(
			{ data, files: changes, vaultId }: ItemChange,
			progress: FileProgress,
		): Promise<boolean> {
			if (!item) return false;
			const hasFileChanges = Object.values(changes).some((it) => it.length > 0);
			// A file that is gone does not come back when Core refuses the rest.
			if (data && hasFileChanges)
				await checkItem.mutateAsync({ item: item.projection, data });
			for (const { id, name, file } of changes.added) {
				const { attachmentId } = await files.upload.mutateAsync({
					accountId: item.accountId,
					itemId: item.id,
					name,
					file,
				});
				progress.stored(id, attachmentId);
			}
			for (const { id, name } of changes.renamed)
				await files.rename.mutateAsync({ attachmentId: id, newName: name });
			for (const id of changes.removed) {
				await files.remove.mutateAsync(id);
				progress.removed(id);
			}
			const edit =
				data && (await updateItem.mutateAsync({ item: item.projection, data }));
			if (edit)
				reportItemEdit(edit, m.item_changes_saved(), m.unsaved_status());
			// Whoever moves the Item says so.
			else if (vaultId === item.vaultId) toast(m.item_changes_saved());
			setOpened(null);
			return !edit || edit.type === "accepted";
		},
	};
}

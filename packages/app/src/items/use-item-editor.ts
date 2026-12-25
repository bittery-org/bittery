import type { RuntimeItemEdit } from "@bittery/client-runtime/client";
import { unsavedReason } from "@bittery/client-runtime/presentation";
import {
	useAccountPresentationState,
	useRuntimeItemsView,
	useRuntimeTravelMode,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { type Messages, useToast } from "../frame/messages";
import { useRuntimeItemAttachments } from "../runtime/use-runtime-item-attachments";
import {
	useCheckItem,
	useUpdateItem,
} from "../runtime/use-runtime-item-mutations";
import type { FileProgress, ItemChange } from "./entry/use-entry-form";
import type { Writing } from "./entry/writing";
import type { Item } from "./items-provider";

/** Says how an edit ended. One that was not saved is in the list, with everything the person typed. */
export function reportItemEdit(
	toast: Messages,
	edit: RuntimeItemEdit,
	saved: string,
	notSaved: string,
): void {
	if (edit.type === "accepted") toast.success(saved);
	else
		toast.error(notSaved, { description: unsavedReason(edit.rejectionCode) });
}

/** Whether an Item that is still on the page lies in a Vault that somebody has left at home. */
export function useIsLeftBehind() {
	const { accountId, vaults } = useRuntimeItemsView();
	const travel = useRuntimeTravelMode(accountId);
	const isTravelling = travel.state === "ready" && travel.value.isOn;
	return ({ vaultId }: Pick<Item, "vaultId">) =>
		isTravelling && !vaults.some(({ id }) => id === vaultId);
}

/**
 * The form of an Item. It keeps the Item as it was when the form opened, because what the person types
 * belongs to that, whatever happens to the Item meanwhile. If the Item or its Vault is gone by then, Core
 * keeps the change as not saved. It closes with its Account, and a journey takes it away with its Vault.
 */
export function useItemEditor(accountId: string | null) {
	const { m } = useI18n();
	const toast = useToast();
	const updateItem = useUpdateItem();
	const checkItem = useCheckItem();
	const [opened, setOpened, readOpened] = useAccountPresentationState<{
		item: Item;
		written: { current: Writing | null };
	}>(accountId);
	const isGone = useIsLeftBehind();
	const item = opened && !isGone(opened.item) ? opened.item : null;
	const files = useRuntimeItemAttachments(item);

	return {
		item,
		/** What somebody has written in the form so far. */
		written: opened?.written,
		open: (item: Item) => setOpened({ item, written: { current: null } }),
		close: () => setOpened(null),
		/**
		 * Files need the Server, the rest does not, and Core changes no file while an edit of the Item waits
		 * to be sent. So they go first. If one is refused, the form stays and knows what is done already.
		 * Answers whether the Item has the change now.
		 */
		async submit(
			{ data, removedPasskeys, files: changes, vaultId }: ItemChange,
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
				data &&
				(await updateItem.mutateAsync({
					item: item.projection,
					data,
					removedPasskeys,
				}));
			// Whoever moves the Item says that it is saved, once it is there.
			const isMoving = vaultId !== item.vaultId;
			if (edit && !(isMoving && edit.type === "accepted"))
				reportItemEdit(toast, edit, m.item_changes_saved(), m.unsaved_status());
			else if (!isMoving) toast(m.item_changes_saved());
			// Somebody may have gone on to another form meanwhile.
			if (readOpened()?.item === item) setOpened(null);
			return !edit || edit.type === "accepted";
		},
	};
}

import {
	type RuntimeItemEdit,
	RuntimeRequestError,
} from "@bittery/client-runtime/client";
import {
	errorText,
	isCancelled,
	unsavedReason,
} from "@bittery/client-runtime/presentation";
import {
	useAccountPresentationState,
	useRuntimeClient,
	useRuntimeItemsView,
	useRuntimeTravelMode,
} from "@bittery/client-runtime/react";
import { useI18n } from "@bittery/i18n/react";
import { type Messages, useToast } from "../frame/messages";
import { useRuntimeItemAttachments } from "../runtime/use-runtime-item-attachments";
import {
	useCheckItem,
	useMoveItem,
	useUpdateItem,
} from "../runtime/use-runtime-item-mutations";
import { useDropDraft } from "./entry/kept-draft";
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
	const runtime = useRuntimeClient();
	const dropDraft = useDropDraft(accountId);
	const { items } = useRuntimeItemsView();
	const updateItem = useUpdateItem();
	const moveItem = useMoveItem();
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
		open: (item: Item, written: Writing | null = null) =>
			setOpened({ item, written: { current: written } }),
		close: () => setOpened(null),
		/**
		 * Files need the Server, the rest does not, and Core changes no file while an edit of the Item waits
		 * to be sent. So they go first. If one is refused, the form stays and knows what is done already.
		 *
		 * An Item that goes to another Vault goes there first, together with what somebody wrote, and its
		 * files follow. So nobody in the Vault that it leaves gets to see any of it. Each step names the
		 * chosen Vault, and Core lets nothing into another one.
		 * Answers whether the Item has everything now.
		 */
		async submit(
			{ data, removedPasskeys, files: changes, vaultId, moved }: ItemChange,
			progress: FileProgress,
		): Promise<boolean> {
			if (!item) return false;
			/** Whether the Item is still where this form has put it. */
			const isThere =
				moved !== null &&
				items.some(
					({ id, vaultId, unsaved }) =>
						id === item.id && vaultId === moved.vaultId && !unsaved,
				);
			const now = isThere ? moved : item.projection;
			const isMoving = moved !== null || vaultId !== item.vaultId;
			const title = data?.title.trim() ?? item.title;
			/** What to say if the next file fails. */
			let missing = "";
			const changeFiles = async () => {
				for (const [sent, { id, name, file }] of changes.added.entries()) {
					const count = changes.added.length - sent;
					missing =
						count === 1
							? m.files_left_title({ title })
							: m.files_left_title_many({ title, count });
					const { attachmentId } = await files.upload.mutateAsync({
						accountId: item.accountId,
						itemId: item.id,
						name,
						file,
						vaultId,
					});
					progress.stored(id, attachmentId);
				}
				for (const { id, name } of changes.renamed) {
					missing = m.files_left_name({ title, name });
					await files.rename.mutateAsync({
						attachmentId: id,
						newName: name,
						vaultId,
					});
					progress.renamed(id, name);
				}
				for (const id of changes.removed) {
					const name = item.attachments?.find((it) => it.id === id)?.name ?? "";
					missing = m.files_left_there({ title, name });
					await files.remove.mutateAsync({ attachmentId: id, vaultId });
					progress.removed(id);
				}
			};
			const close = () => {
				// Somebody may have gone on to another form meanwhile.
				if (readOpened()?.item !== item) return;
				setOpened(null);
				dropDraft();
			};
			const giveUp = () => {
				const isWithoutFiles = changes.added.length > 0;
				toast.error(m.unsaved_status(), {
					description: isWithoutFiles ? m.form_kept_files() : undefined,
				});
				close();
				return false;
			};
			/** Core shows what it has accepted before it answers, so nobody else has changed this. */
			const shownIn = (vaultId: string) => {
				const shown = runtime.items(item.accountId).getSnapshot();
				return shown.state === "ready"
					? shown.value.items.find(
							(it) =>
								it.itemId === item.id && it.vaultId === vaultId && !it.unsaved,
						)
					: undefined;
			};
			const count = Object.values(changes).flat().length;
			if (!isMoving && count > 0) {
				// A file that is gone does not come back when Core refuses the rest.
				if (data) await checkItem.mutateAsync({ item: item.projection, data });
				await changeFiles();
			}
			const edit = data
				? await updateItem.mutateAsync({
						item: now,
						data,
						removedPasskeys,
						targetVaultId: vaultId,
					})
				: null;
			if (edit && edit.type !== "accepted") {
				reportItemEdit(toast, edit, "", m.unsaved_status());
				close();
				return false;
			}
			if (!isMoving) {
				toast.success(m.item_changes_saved());
				close();
				return true;
			}
			if (!edit) {
				// The Server has refused the move since.
				if (moved && !isThere) return giveUp();
				if (vaultId !== now.vaultId)
					await moveItem.mutateAsync({
						accountId: item.accountId,
						itemId: item.id,
						targetVaultId: vaultId,
					});
			}
			if (count > 0) {
				progress.moved(shownIn(vaultId) ?? { ...item.projection, vaultId });
				try {
					await changeFiles();
				} catch (error) {
					if (isCancelled(error)) return false;
					// The Server has refused the move. Core has what somebody wrote, and nobody but them the files.
					if (
						error instanceof RuntimeRequestError &&
						error.code === "NOT_APPLIED"
					)
						return giveUp();
					toast.error(missing, { description: errorText(error) });
					return false;
				}
			}
			close();
			return true;
		},
	};
}

import { errorText, isCancelled } from "@bittery/client-runtime/presentation";
import { useI18n } from "@bittery/i18n/react";
import { useToast } from "../frame/messages";
import {
	useDeleteItem,
	useRestoreItem,
} from "../runtime/use-runtime-item-mutations";
import type { Item } from "./items-provider";

/** Does something for the person, and says what went wrong or how to take it back. */
export function useWithUndo() {
	const { m } = useI18n();
	const toast = useToast();
	/** Answers whether nothing went wrong. */
	const attempt = async (work: () => Promise<unknown>) => {
		try {
			await work();
			return true;
		} catch (error) {
			if (!isCancelled(error)) toast.error(errorText(error));
			return false;
		}
	};
	/** The way back says nothing more, so it offers no way back itself. */
	const sayWithUndo = (message: string, undo: () => Promise<unknown>) =>
		toast(message, {
			action: { label: m.undo(), onClick: () => void attempt(undo) },
		});
	return { attempt, sayWithUndo };
}

/** Into the Trash and out of it. Each one says whether it worked, and offers the other as the way back. */
export function useTrash() {
	const { m } = useI18n();
	const { attempt, sayWithUndo } = useWithUndo();
	const deleteItem = useDeleteItem();
	const restoreItem = useRestoreItem();
	const both = ({ accountId, id: itemId }: Item) => ({
		put: () => deleteItem.mutateAsync({ accountId, itemId }),
		take: () => restoreItem.mutateAsync({ accountId, itemId }),
	});
	return {
		trash: (item: Item) =>
			attempt(async () => {
				const { put, take } = both(item);
				await put();
				sayWithUndo(m.item_trashed({ title: item.title }), take);
			}),
		restore: (item: Item) =>
			attempt(async () => {
				const { put, take } = both(item);
				await take();
				const { title, vault } = item;
				sayWithUndo(m.item_restored({ title, vault: vault.name }), put);
			}),
	};
}

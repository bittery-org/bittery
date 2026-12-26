import type {
	MoveItemInput,
	PermanentlyDeleteItemInput,
	RestoreItemInput,
	SetItemFavoriteInput,
	TrashItemInput,
} from "@bittery/client-runtime/client";
import type {
	EditableItemDraft,
	ItemProjection,
} from "@bittery/client-runtime/protocol";
import {
	useRuntimeClient,
	useRuntimeMutation,
} from "@bittery/client-runtime/react";
import type { PublicDecryptedItemData } from "@bittery/shared/types";

export interface UpdateItemInput {
	/** The Item as the person saw it when they began. Core refuses to build on anything else. */
	item: ItemProjection;
	data: Partial<PublicDecryptedItemData>;
	/** The credential IDs of passkeys that go with this edit. */
	removedPasskeys?: string[];
	/** Where the Item goes with this edit, if it does not stay. */
	targetVaultId?: string;
}

export function mergeRuntimeItemDraft(
	item: ItemProjection,
	data: Partial<PublicDecryptedItemData>,
): EditableItemDraft {
	if (item.data.category === "login") {
		if (Object.hasOwn(data, "passkeys"))
			throw new Error("An edit only names the passkeys that go");
		// Core keeps both with the Item.
		const { passkeys: _, passwordHistory: __, ...editable } = item.data.data;
		return {
			category: "login",
			data: { ...editable, ...data },
		} as EditableItemDraft;
	}
	return {
		...item.data,
		data: { ...item.data.data, ...data },
	} as EditableItemDraft;
}

export function useUpdateItem() {
	const runtime = useRuntimeClient();
	return useRuntimeMutation({
		accountId: ({ item }: UpdateItemInput) => item.accountId,
		mutationFn: async (
			{ item, data, removedPasskeys = [], targetVaultId }: UpdateItemInput,
			signal,
		) => {
			if (!item.editGuard)
				throw new Error("Runtime Item edit authority is unavailable");
			return runtime.updateItem(
				{
					accountId: item.accountId,
					itemId: item.itemId,
					guard: item.editGuard,
					draft: mergeRuntimeItemDraft(item, data),
					removedPasskeys,
					targetVaultId,
				},
				{ signal },
			);
		},
	});
}

/** Fails as `useUpdateItem` would if Core refuses a line, and saves nothing. */
export function useCheckItem() {
	const runtime = useRuntimeClient();
	return useRuntimeMutation({
		accountId: ({ item }: UpdateItemInput) => item.accountId,
		mutationFn: async ({ item, data }: UpdateItemInput, signal) => {
			if (!item.editGuard)
				throw new Error("Runtime Item edit authority is unavailable");
			return runtime.checkItemDraft(
				{
					accountId: item.accountId,
					guard: item.editGuard,
					draft: mergeRuntimeItemDraft(item, data),
				},
				{ signal },
			);
		},
	});
}

export function useToggleFavorite() {
	const runtime = useRuntimeClient();
	return useRuntimeMutation({
		accountId: (input: SetItemFavoriteInput) => input.accountId,
		mutationFn: (input: SetItemFavoriteInput, signal) =>
			runtime.setItemFavorite(input, { signal }),
	});
}

export function useDeleteItem() {
	const runtime = useRuntimeClient();
	return useRuntimeMutation({
		accountId: (input: TrashItemInput) => input.accountId,
		mutationFn: (input: TrashItemInput, signal) =>
			runtime.trashItem(input, { signal }),
	});
}

export function useRestoreItem() {
	const runtime = useRuntimeClient();
	return useRuntimeMutation({
		accountId: (input: RestoreItemInput) => input.accountId,
		mutationFn: (input: RestoreItemInput, signal) =>
			runtime.restoreItem(input, { signal }),
	});
}

export function usePermanentDeleteItem() {
	const runtime = useRuntimeClient();
	return useRuntimeMutation({
		accountId: (input: PermanentlyDeleteItemInput) => input.accountId,
		mutationFn: (input: PermanentlyDeleteItemInput, signal) =>
			runtime.permanentlyDeleteItem(input, { signal }),
	});
}

export function useMoveItem() {
	const runtime = useRuntimeClient();
	return useRuntimeMutation({
		accountId: (input: MoveItemInput) => input.accountId,
		mutationFn: (input: MoveItemInput, signal) =>
			runtime.moveItem(input, { signal }),
	});
}

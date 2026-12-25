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

interface ToggleFavoriteInput {
	itemId: string;
	vaultId: string;
	accountId: string;
	favorite: boolean;
}

interface ItemAddressInput {
	itemId: string;
	vaultId: string;
	accountId: string;
}

export interface MoveItemInput {
	itemId: string;
	targetVaultId: string;
	accountId: string;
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
		accountId: (input: ToggleFavoriteInput) => input.accountId,
		mutationFn: (input: ToggleFavoriteInput, signal) =>
			runtime.setItemFavorite(
				{
					accountId: input.accountId,
					itemId: input.itemId,
					favorite: input.favorite,
				},
				{ signal },
			),
	});
}

export function useDeleteItem() {
	const runtime = useRuntimeClient();
	return useRuntimeMutation({
		accountId: (input: ItemAddressInput) => input.accountId,
		mutationFn: (input: ItemAddressInput, signal) =>
			runtime.trashItem(
				{
					accountId: input.accountId,
					itemId: input.itemId,
				},
				{ signal },
			),
	});
}

export function useRestoreItem() {
	const runtime = useRuntimeClient();
	return useRuntimeMutation({
		accountId: (input: ItemAddressInput) => input.accountId,
		mutationFn: (input: ItemAddressInput, signal) =>
			runtime.restoreItem(
				{
					accountId: input.accountId,
					itemId: input.itemId,
				},
				{ signal },
			),
	});
}

export function usePermanentDeleteItem() {
	const runtime = useRuntimeClient();
	return useRuntimeMutation({
		accountId: (input: ItemAddressInput) => input.accountId,
		mutationFn: (input: ItemAddressInput, signal) =>
			runtime.permanentlyDeleteItem(
				{
					accountId: input.accountId,
					itemId: input.itemId,
				},
				{ signal },
			),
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

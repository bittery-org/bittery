import {
	canWriteVault,
	creatableVaults,
	errorText,
} from "@bittery/client-runtime/presentation";
import { useRuntimeItemsView } from "@bittery/client-runtime/react";
import { useAvailableTags } from "@bittery/core/hooks";
import { m as messages } from "@bittery/i18n/paraglide/messages";
import type {
	DecryptedItemData,
	ItemCategory,
	PublicDecryptedItem,
} from "@bittery/shared/types";
import {
	Badge,
	Button,
	CreateItemSheet,
	cn,
	Dialog,
	DialogContent,
	DialogDescription,
	DialogFooter,
	DialogHeader,
	DialogTitle,
	EditItemSheet,
	toast,
} from "@bittery/ui";
import { IconStar as Star } from "@bittery/ui/icons";
import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { useMemo, useState } from "react";
import { z } from "zod";
import { ItemDetailPane } from "@/components/vault/item-detail-pane";
import { ItemList } from "@/components/vault/item-list";
import { ItemListState } from "@/components/vault/item-list-state";
import { useAcceptItem } from "@/hooks/use-accept-item";
import {
	useDeleteItem,
	useUpdateItem,
} from "@/hooks/use-runtime-item-mutations";
import { useI18n } from "@/providers/i18n-provider";

export const Route = createFileRoute("/_app/vaults/favorites")({
	validateSearch: z.object({
		itemId: z.string().optional(),
	}),
	component: FavoritesPage,
	head: () => ({
		meta: [{ title: messages.vaults_favorites_title() }],
	}),
});

function FavoritesPage() {
	const navigate = useNavigate();
	const { m } = useI18n();
	const { itemId: selectedItemIdFromSearch } = Route.useSearch();

	const {
		listedItems: allItems,
		accountId,
		vaults,
		state: itemsState,
	} = useRuntimeItemsView();
	const favoriteItems = useMemo(
		() => allItems.filter((item) => item.favorite),
		[allItems],
	);
	const availableTags = useAvailableTags(favoriteItems);
	const acceptItem = useAcceptItem();
	const updateItem = useUpdateItem();
	const deleteItem = useDeleteItem();

	const [isCreateItemSheetOpen, setIsCreateItemSheetOpen] = useState(false);
	const [isEditItemDialogOpen, setIsEditItemDialogOpen] = useState(false);
	const [isDeleteItemDialogOpen, setIsDeleteItemDialogOpen] = useState(false);

	const selectedItemId =
		selectedItemIdFromSearch &&
		favoriteItems.some((item) => item.id === selectedItemIdFromSearch)
			? selectedItemIdFromSearch
			: null;
	const selectedItem =
		selectedItemId === null
			? null
			: (favoriteItems.find((item) => item.id === selectedItemId) ?? null);

	const canWriteItems = selectedItem
		? canWriteVault(vaults, selectedItem.vaultId)
		: true;

	const handleItemSelect = (item: PublicDecryptedItem) => {
		navigate({ to: "/vaults/favorites", search: { itemId: item.id } });
	};

	const handleCloseDetail = () => {
		navigate({ to: "/vaults/favorites", search: { itemId: undefined } });
	};

	const handleCreateItem = async (
		data: DecryptedItemData,
		vaultId: string,
		category: ItemCategory,
	) => {
		const result = await acceptItem.accept({
			accountId,
			vaultId,
			category,
			data,
		});
		navigate({ to: "/vaults/favorites", search: { itemId: result.itemId } });
		setIsCreateItemSheetOpen(false);
		toast.success(m.vaults_detail_toast_item_created());
	};

	const handleUpdateItem = async (data: DecryptedItemData) => {
		if (!selectedItem) return;
		await updateItem.mutateAsync({
			itemId: selectedItem.id,
			vaultId: selectedItem.vaultId,
			accountId: selectedItem.accountId,
			data,
		});
		setIsEditItemDialogOpen(false);
		toast.success(m.vaults_detail_toast_item_updated());
	};

	const handleDeleteItem = async () => {
		if (!selectedItem) return;
		try {
			await deleteItem.mutateAsync({
				itemId: selectedItem.id,
				vaultId: selectedItem.vaultId,
				accountId: selectedItem.accountId,
			});
			setIsDeleteItemDialogOpen(false);
			navigate({ to: "/vaults/favorites", search: { itemId: undefined } });
			toast.success(m.vaults_detail_toast_item_moved_to_trash());
		} catch (error) {
			toast.error(errorText(error));
		}
	};

	const itemFormVaults = creatableVaults(vaults);

	return (
		<>
			{/* Middle pane: favorites list */}
			<div
				className={cn(
					"flex w-full shrink-0 flex-col border-r md:w-78",
					selectedItemId && "hidden md:flex",
				)}
			>
				<div className="flex h-11 shrink-0 items-center gap-2 border-b px-2.5 xl:h-12">
					<Star
						className="size-3.5 shrink-0 text-yellow-500"
						fill="currentColor"
					/>
					<span className="truncate font-medium text-sm">
						{m.vaults_favorites_title()}
					</span>
					<Badge variant="secondary" className="ml-auto shrink-0">
						{favoriteItems.length}
					</Badge>
				</div>
				<div className="flex min-h-0 flex-1 flex-col overflow-hidden py-1">
					{itemsState !== "ready" ? (
						<ItemListState state={itemsState} />
					) : favoriteItems.length === 0 ? (
						<div className="flex flex-1 flex-col items-center justify-center p-8 text-center">
							<h3 className="mb-2 font-semibold">
								{m.vaults_favorites_empty_title()}
							</h3>
							<p className="text-muted-foreground text-sm">
								{m.vaults_favorites_empty_description()}
							</p>
						</div>
					) : (
						<ItemList
							items={favoriteItems}
							isLoading={false}
							onItemSelect={handleItemSelect}
							selectedItemId={selectedItemId ?? undefined}
						/>
					)}
				</div>
			</div>

			{/* Right pane: item detail */}
			<ItemDetailPane
				selectedItem={selectedItem}
				selectedItemId={selectedItemId}
				availableTags={availableTags}
				canWriteItems={canWriteItems}
				onClose={handleCloseDetail}
				onEdit={() => setIsEditItemDialogOpen(true)}
				onDelete={() => setIsDeleteItemDialogOpen(true)}
			/>

			{/* Create Item Sheet */}
			<CreateItemSheet
				open={isCreateItemSheetOpen}
				onOpenChange={setIsCreateItemSheetOpen}
				vaults={itemFormVaults}
				selectedVaultId={itemFormVaults[0]?.id}
				onCreateItem={handleCreateItem}
			/>

			{/* Edit Item Sheet */}
			<EditItemSheet
				open={isEditItemDialogOpen && !!selectedItem}
				onOpenChange={setIsEditItemDialogOpen}
				item={selectedItem}
				onUpdateItem={handleUpdateItem}
				isSubmitting={updateItem.isPending}
				dataTestId="edit-item-dialog"
			/>

			{/* Delete Item Dialog */}
			<Dialog
				open={isDeleteItemDialogOpen && !!selectedItem}
				onOpenChange={setIsDeleteItemDialogOpen}
			>
				<DialogContent data-testid="delete-item-dialog">
					<DialogHeader>
						<DialogTitle>
							{m.vaults_detail_delete_item_dialog_title()}
						</DialogTitle>
						<DialogDescription>
							{m.vaults_detail_delete_item_dialog_description()}
						</DialogDescription>
					</DialogHeader>
					<DialogFooter>
						<Button
							variant="outline"
							onClick={() => setIsDeleteItemDialogOpen(false)}
							disabled={deleteItem.isPending}
						>
							{m.vaults_detail_delete_item_dialog_action_cancel()}
						</Button>
						<Button
							variant="destructive"
							onClick={handleDeleteItem}
							disabled={deleteItem.isPending}
						>
							{m.vaults_detail_delete_item_dialog_action_confirm()}
						</Button>
					</DialogFooter>
				</DialogContent>
			</Dialog>
		</>
	);
}

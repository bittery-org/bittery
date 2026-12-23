import type { ConvertVaultTypeInput } from "@bittery/client-runtime/client";
import {
	creatableVaults,
	errorText,
	findRuntimeVault,
} from "@bittery/client-runtime/presentation";
import {
	useRuntimeClient,
	useRuntimeItemsView,
	useRuntimeMutation,
} from "@bittery/client-runtime/react";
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
	DropdownMenu,
	DropdownMenuContent,
	DropdownMenuItem,
	DropdownMenuSeparator,
	DropdownMenuTrigger,
	EditItemSheet,
	Skeleton,
	toast,
	VaultAvatar,
} from "@bittery/ui";
import {
	IconEllipsis as Dots,
	IconLock as Lock,
	IconPlus as Plus,
	IconUsers as Users,
} from "@bittery/ui/icons";
import { useQuery } from "@tanstack/react-query";
import { createFileRoute, useNavigate } from "@tanstack/react-router";
import { useMemo, useState } from "react";
import { z } from "zod";
import { ItemDetailPane } from "@/components/vault/item-detail-pane";
import { ItemList } from "@/components/vault/item-list";
import { ItemListState } from "@/components/vault/item-list-state";
import { AddMemberDialog } from "@/components/vaults/add-member-dialog";
import { UnconfirmedKeyNotice } from "@/components/vaults/unconfirmed-key-notice";
import { VaultKeyNotice } from "@/components/vaults/vault-key-notice";
import { VaultMemberList } from "@/components/vaults/vault-member-list";
import { useAcceptItem } from "@/hooks/use-accept-item";
import {
	useDeleteItem,
	useUpdateItem,
} from "@/hooks/use-runtime-item-mutations";
import { useI18n } from "@/providers/i18n-provider";

export const Route = createFileRoute("/_app/vaults/$vaultId/")({
	validateSearch: z.object({
		itemId: z.string().optional(),
	}),
	component: VaultDetailPage,
	head: () => ({
		meta: [{ title: messages.vaults_detail_meta_title() }],
	}),
});

function VaultDetailPage() {
	const { vaultId } = Route.useParams();
	const { itemId: selectedItemIdFromSearch } = Route.useSearch();
	const navigate = useNavigate();
	const runtime = useRuntimeClient();
	const { m } = useI18n();

	const [isCreateItemSheetOpen, setIsCreateItemSheetOpen] = useState(false);
	const [isEditItemDialogOpen, setIsEditItemDialogOpen] = useState(false);
	const [isDeleteItemDialogOpen, setIsDeleteItemDialogOpen] = useState(false);
	const [isMembersDialogOpen, setIsMembersDialogOpen] = useState(false);
	const [isMakeSharedDialogOpen, setIsMakeSharedDialogOpen] = useState(false);
	const [isMakePrivateDialogOpen, setIsMakePrivateDialogOpen] = useState(false);

	const {
		listedItems: allItems,
		unreadable,
		accountId,
		vaults,
		state: itemsState,
	} = useRuntimeItemsView();
	// The Runtime names this Vault in the same projection as its Items, so the header,
	// the role and the member affordances all read one source.
	const vault = findRuntimeVault(vaults, vaultId);
	const decryptedItems = useMemo(
		() => allItems.filter((item) => item.vaultId === vaultId),
		[allItems, vaultId],
	);
	const selectedItemId =
		selectedItemIdFromSearch &&
		decryptedItems.some((item) => item.id === selectedItemIdFromSearch)
			? selectedItemIdFromSearch
			: null;
	const selectedItem =
		selectedItemId === null
			? null
			: (decryptedItems.find((item) => item.id === selectedItemId) ?? null);
	const acceptItem = useAcceptItem();
	const updateItem = useUpdateItem();
	const deleteItem = useDeleteItem();
	const convertVaultType = useRuntimeMutation({
		accountId: () => accountId,
		mutationFn: (input: ConvertVaultTypeInput, signal) =>
			runtime.convertVaultType(input, { signal }),
	});

	const membersQuery = useQuery({
		queryKey: ["runtime", "vaultMembers", accountId, vaultId],
		queryFn: ({ signal }) => {
			if (!accountId) throw new Error("No unlocked Account");
			return runtime.listVaultMembers({ accountId, vaultId }, { signal });
		},
		// The Server cannot name the members of a Vault that it does not have yet.
		enabled: accountId !== null && vault !== null,
	});

	// Somebody may have left since the last answer, so the dialog always asks again.
	const openMembersDialog = () => {
		setIsMembersDialogOpen(true);
		void membersQuery.refetch();
	};

	const availableTags = useAvailableTags(decryptedItems);

	const role = vault?.role;
	const isOwner = role === "owner";
	const canWriteItems = vault?.writable === true;
	const canManageMembers = role === "owner" || role === "admin";
	const canMakeShared = isOwner && vault?.type === "personal";
	const canMakePrivate = isOwner && vault?.type === "team";
	const hasMemberData = Array.isArray(membersQuery.data);
	const memberCount = membersQuery.data?.length ?? 0;
	const canMakePrivateNow =
		canMakePrivate && hasMemberData && memberCount === 1;
	const showMakePrivateDisabledAction = canMakePrivate && !canMakePrivateNow;
	const showMakePrivateDisabledReason =
		canMakePrivate && hasMemberData && memberCount > 1;
	const hasVaultConversionActions =
		canMakeShared || canMakePrivateNow || showMakePrivateDisabledAction;
	const hasManageActions = canManageMembers || hasVaultConversionActions;
	const itemCount = decryptedItems.length;

	const handleItemSelect = (item: PublicDecryptedItem) => {
		navigate({
			to: "/vaults/$vaultId",
			params: { vaultId },
			search: { itemId: item.id },
		});
	};

	const handleCloseDetail = () => {
		navigate({
			to: "/vaults/$vaultId",
			params: { vaultId },
			search: { itemId: undefined },
		});
	};

	const handleCreateItem = async (
		data: DecryptedItemData,
		targetVaultId: string,
		category: ItemCategory,
	) => {
		if (targetVaultId !== vaultId) {
			throw new Error("Vault account is unavailable");
		}
		const result = await acceptItem.accept({
			accountId,
			vaultId: targetVaultId,
			category,
			data,
		});
		navigate({
			to: "/vaults/$vaultId",
			params: { vaultId },
			search: { itemId: result.itemId },
		});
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
			navigate({
				to: "/vaults/$vaultId",
				params: { vaultId },
				search: { itemId: undefined },
			});
			toast.success(m.vaults_detail_toast_item_moved_to_trash());
		} catch (error) {
			toast.error(errorText(error));
		}
	};

	const handleConvertVaultType = async (targetType: "personal" | "team") => {
		try {
			if (!vault) throw new Error();
			await convertVaultType.mutateAsync({
				accountId: vault.accountId,
				vaultId,
				vaultType: targetType === "team" ? "shared" : "personal",
			});
			if (targetType === "team") {
				setIsMakeSharedDialogOpen(false);
				toast.success(m.vaults_detail_toast_convert_to_shared_success());
			} else {
				setIsMakePrivateDialogOpen(false);
				toast.success(m.vaults_detail_toast_convert_to_private_success());
			}
		} catch (error) {
			toast.error(errorText(error, m.vaults_detail_toast_convert_failed()));
		}
	};

	if (itemsState === "loading") {
		return (
			<div className="flex w-full flex-1 items-center justify-center">
				<Skeleton className="h-48 w-64 rounded-xl" />
			</div>
		);
	}

	// A locked or unreachable Runtime has not said this Vault is missing. Saying so here
	// would turn a lock screen into "your Vault is gone".
	if (itemsState !== "ready") {
		return (
			<div className="flex min-h-0 w-full flex-1 flex-col">
				<ItemListState state={itemsState} />
			</div>
		);
	}

	if (!vault) {
		return (
			<div className="flex w-full flex-1 flex-col items-center justify-center gap-3 text-center">
				<div className="flex h-12 w-12 items-center justify-center rounded-full bg-muted">
					<Lock className="h-6 w-6 text-muted-foreground" />
				</div>
				<p className="text-muted-foreground">
					{m.vaults_detail_empty_not_found()}
				</p>
			</div>
		);
	}

	// Item forms offer the Vault when the Runtime membership permits writing.
	const itemFormVaults = creatableVaults([vault]);

	return (
		<>
			{/* Middle pane: vault header + item list */}
			<div
				data-testid="vault-detail-list"
				data-vault-id={vaultId}
				className={cn(
					"flex w-full shrink-0 flex-col border-r md:w-78",
					selectedItemId && "hidden md:flex",
				)}
			>
				{/* Vault header */}
				<div className="flex h-11 shrink-0 items-center gap-2 border-b px-2.5 xl:h-12">
					<VaultAvatar
						name={vault.name}
						icon={vault.icon}
						imageUrl={vault.imageUrl}
						size="xs"
					/>
					<span className="min-w-0 truncate font-medium text-sm">
						{vault.name}
					</span>
					<Badge variant="secondary" className="ml-auto shrink-0">
						{itemCount}
					</Badge>
					<div className="flex shrink-0 items-center gap-1">
						{itemFormVaults.length > 0 && (
							<Button
								variant="ghost"
								size="sm"
								className="size-7 p-0"
								onClick={() => setIsCreateItemSheetOpen(true)}
								data-testid="new-item-button"
							>
								<Plus className="size-3.5" />
							</Button>
						)}
						{hasManageActions && (
							<DropdownMenu>
								<DropdownMenuTrigger asChild>
									<Button
										variant="ghost"
										size="sm"
										className="size-7 p-0"
										data-testid="vault-menu-button"
									>
										<Dots className="size-3.5" />
									</Button>
								</DropdownMenuTrigger>
								<DropdownMenuContent align="end">
									{canManageMembers && (
										<DropdownMenuItem onClick={openMembersDialog}>
											<Users className="h-4 w-4" />
											{m.vaults_detail_tab_members()}
										</DropdownMenuItem>
									)}
									{canManageMembers && hasVaultConversionActions && (
										<DropdownMenuSeparator />
									)}
									{canMakeShared && (
										<DropdownMenuItem
											onClick={() => setIsMakeSharedDialogOpen(true)}
											disabled={convertVaultType.isPending}
											data-testid="make-shared-button"
										>
											<Users className="h-4 w-4" />
											{m.vaults_detail_convert_action_make_shared()}
										</DropdownMenuItem>
									)}
									{canMakePrivateNow && (
										<DropdownMenuItem
											onClick={() => setIsMakePrivateDialogOpen(true)}
											disabled={convertVaultType.isPending}
											data-testid="make-private-button"
										>
											<Lock className="h-4 w-4" />
											{m.vaults_detail_convert_action_make_private()}
										</DropdownMenuItem>
									)}
									{showMakePrivateDisabledAction && (
										<DropdownMenuItem
											disabled
											data-testid="make-private-button-disabled"
										>
											<Lock className="h-4 w-4" />
											{m.vaults_detail_convert_action_make_private()}
										</DropdownMenuItem>
									)}
									{showMakePrivateDisabledReason && (
										<DropdownMenuItem disabled>
											{m.vaults_detail_convert_make_private_disabled_reason({
												count: memberCount,
											})}
										</DropdownMenuItem>
									)}
								</DropdownMenuContent>
							</DropdownMenu>
						)}
					</div>
				</div>

				{vault.unconfirmedKeyId !== null && (
					<UnconfirmedKeyNotice
						accountId={vault.accountId}
						vaultId={vaultId}
						keyId={vault.unconfirmedKeyId}
					/>
				)}
				{vault.needsNewKey && (
					<VaultKeyNotice vaultId={vaultId} members={membersQuery.data ?? []} />
				)}

				{/* Item list */}
				<div className="flex min-h-0 flex-1 flex-col overflow-hidden py-1">
					<ItemList
						items={decryptedItems}
						unreadable={unreadable.filter((item) => item.vaultId === vaultId)}
						isLoading={false}
						onItemSelect={handleItemSelect}
						selectedItemId={selectedItemId ?? undefined}
					/>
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
				selectedVaultId={vaultId}
				onCreateItem={handleCreateItem}
			/>

			{/* Edit Item Sheet */}
			<EditItemSheet
				open={isEditItemDialogOpen && !!selectedItem}
				onOpenChange={setIsEditItemDialogOpen}
				item={selectedItem}
				onUpdateItem={handleUpdateItem}
				isSubmitting={updateItem.isPending || !canWriteItems}
				dataTestId="edit-item-dialog"
			/>

			{/* Delete Item Confirmation Dialog */}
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
							data-testid="delete-item-cancel-button"
						>
							{m.vaults_detail_delete_item_dialog_action_cancel()}
						</Button>
						<Button
							variant="destructive"
							onClick={handleDeleteItem}
							disabled={deleteItem.isPending || !canWriteItems}
							data-testid="delete-item-confirm-button"
						>
							{m.vaults_detail_delete_item_dialog_action_confirm()}
						</Button>
					</DialogFooter>
				</DialogContent>
			</Dialog>

			{/* Members Dialog */}
			<Dialog open={isMembersDialogOpen} onOpenChange={setIsMembersDialogOpen}>
				<DialogContent className="max-w-2xl">
					<DialogHeader>
						<DialogTitle>{m.vaults_nav_members_dialog_title()}</DialogTitle>
						<DialogDescription>
							{canManageMembers
								? m.vaults_detail_members_description_can_manage()
								: m.vaults_detail_members_description_read_only()}
						</DialogDescription>
					</DialogHeader>
					<div className="space-y-4">
						{canManageMembers && vault.type === "team" && (
							<AddMemberDialog vaultId={vaultId} />
						)}
						{membersQuery.isLoading ? (
							<div className="space-y-1 overflow-hidden rounded-xl border">
								<Skeleton className="h-13 rounded-none" />
								<Skeleton className="h-13 rounded-none" />
							</div>
						) : membersQuery.isError && !membersQuery.data ? (
							<p
								role="alert"
								className="rounded-xl border border-dashed p-5 text-muted-foreground text-sm"
							>
								{errorText(membersQuery.error)}
							</p>
						) : (
							<VaultMemberList
								vaultId={vaultId}
								members={[...(membersQuery.data || [])]}
								userRole={role ?? "member"}
							/>
						)}
						{vault.type === "personal" && (
							<div className="flex items-center gap-3 rounded-xl border border-dashed p-5 text-muted-foreground text-sm">
								<Lock className="h-5 w-5 shrink-0" />
								<p>{m.vaults_detail_members_personal_hint()}</p>
							</div>
						)}
					</div>
					<DialogFooter>
						<Button
							variant="outline"
							onClick={() => setIsMembersDialogOpen(false)}
						>
							{m.vaults_nav_members_dialog_close()}
						</Button>
					</DialogFooter>
				</DialogContent>
			</Dialog>

			{/* Vault Type Conversion Dialogs */}
			<Dialog
				open={isMakeSharedDialogOpen}
				onOpenChange={setIsMakeSharedDialogOpen}
			>
				<DialogContent data-testid="make-shared-dialog">
					<DialogHeader>
						<DialogTitle>
							{m.vaults_detail_convert_confirm_make_shared_title()}
						</DialogTitle>
						<DialogDescription>
							{m.vaults_detail_convert_confirm_make_shared_description()}
						</DialogDescription>
					</DialogHeader>
					<DialogFooter>
						<Button
							variant="outline"
							onClick={() => setIsMakeSharedDialogOpen(false)}
							disabled={convertVaultType.isPending}
						>
							{m.settings_common_action_cancel()}
						</Button>
						<Button
							onClick={() => handleConvertVaultType("team")}
							disabled={convertVaultType.isPending}
							data-testid="make-shared-confirm-button"
						>
							{m.vaults_detail_convert_confirm_make_shared_action_confirm()}
						</Button>
					</DialogFooter>
				</DialogContent>
			</Dialog>

			<Dialog
				open={isMakePrivateDialogOpen}
				onOpenChange={setIsMakePrivateDialogOpen}
			>
				<DialogContent data-testid="make-private-dialog">
					<DialogHeader>
						<DialogTitle>
							{m.vaults_detail_convert_confirm_make_private_title()}
						</DialogTitle>
						<DialogDescription>
							{m.vaults_detail_convert_confirm_make_private_description()}
						</DialogDescription>
					</DialogHeader>
					<DialogFooter>
						<Button
							variant="outline"
							onClick={() => setIsMakePrivateDialogOpen(false)}
							disabled={convertVaultType.isPending}
						>
							{m.settings_common_action_cancel()}
						</Button>
						<Button
							onClick={() => handleConvertVaultType("personal")}
							disabled={convertVaultType.isPending}
							data-testid="make-private-confirm-button"
						>
							{m.vaults_detail_convert_confirm_make_private_action_confirm()}
						</Button>
					</DialogFooter>
				</DialogContent>
			</Dialog>
		</>
	);
}

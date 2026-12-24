import { useItemListFilters, useVaultItems } from "@bittery/core/hooks";
import { ActiveRail } from "@bittery/ui";
import { createFileRoute, Outlet, useParams } from "@tanstack/react-router";
import { useRef } from "react";
import { VaultItemListControls } from "@/components/old-ui/item-list-controls";
import { useI18n } from "@/providers/i18n-provider";
import { ItemListRow } from "../../../components/vault/item-list-row";

export const Route = createFileRoute("/vault/$id")({
	component: RouteComponent,
});

function RouteComponent() {
	const { m } = useI18n();
	const listScrollRef = useRef<HTMLDivElement>(null);
	const { id, itemId } = useParams({ strict: false });

	// Fetch and decrypt items for the selected vault
	const { items: decryptedItems, isLoading } = useVaultItems(id || "");
	const {
		searchQuery,
		setSearchQuery,
		categoryFilter,
		setCategoryFilter,
		sortField,
		setSortField,
		sortDirection,
		setSortDirection,
		filteredItems: items,
		favoriteItems,
		regularItems,
		hasActiveFilters,
	} = useItemListFilters({ items: decryptedItems });

	if (isLoading) {
		return (
			<div className="flex w-78 flex-col border-r bg-background">
				<div className="flex flex-1 items-center justify-center">
					<div className="text-muted-foreground text-sm">
						{m.vaults_favorites_loading()}
					</div>
				</div>
			</div>
		);
	}

	return (
		<>
			<div className="flex w-78 flex-col border-r bg-background">
				<VaultItemListControls
					categoryFilter={categoryFilter}
					onCategoryFilterChange={setCategoryFilter}
					searchQuery={searchQuery}
					onSearchQueryChange={setSearchQuery}
					sortField={sortField}
					onSortFieldChange={setSortField}
					sortDirection={sortDirection}
					onSortDirectionChange={setSortDirection}
				/>
				<div ref={listScrollRef} className="relative flex-1 overflow-y-auto">
					<ActiveRail containerRef={listScrollRef} />
					{items.length === 0 ? (
						<div className="flex h-full flex-col items-center justify-center p-8 text-center">
							<h3 className="mb-2 font-semibold">
								{hasActiveFilters
									? m.vaults_detail_items_list_empty_filtered_title()
									: m.vaults_detail_items_list_empty_default_title()}
							</h3>
							<p className="text-muted-foreground text-sm">
								{hasActiveFilters
									? m.vaults_detail_items_list_empty_filtered_description()
									: m.vaults_detail_items_list_empty_default_description()}
							</p>
						</div>
					) : (
						<div className="flex flex-col gap-px p-1.5">
							{favoriteItems.length > 0 && (
								<>
									<div className="mb-1 px-2.5 pt-1 font-semibold text-[10.5px] text-muted-foreground uppercase tracking-[0.06em]">
										{m.vaults_favorites_title()}
									</div>
									{id &&
										favoriteItems.map((item) => (
											<ItemListRow
												key={item.id}
												item={item}
												isSelected={itemId === item.id}
												linkTo="/vault/$id/$itemId"
												linkParams={{ id, itemId: item.id }}
												vaultId={id}
											/>
										))}
									<div className="mt-4 mb-1 px-2.5 font-semibold text-[10.5px] text-muted-foreground uppercase tracking-[0.06em]">
										{m.vaults_detail_tab_items()}
									</div>
								</>
							)}
							{id &&
								regularItems.map((item) => (
									<ItemListRow
										key={item.id}
										item={item}
										isSelected={itemId === item.id}
										linkTo="/vault/$id/$itemId"
										linkParams={{ id, itemId: item.id }}
										vaultId={id}
									/>
								))}
						</div>
					)}
				</div>
			</div>

			<div className="flex h-full min-w-0 flex-1 flex-col">
				<div className="flex min-w-0 flex-1 flex-col overflow-y-auto">
					<Outlet />
				</div>
			</div>
		</>
	);
}

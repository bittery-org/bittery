import { useI18n } from "@bittery/i18n/react";
import type { ItemCategory } from "@bittery/shared/types";
import {
	Button,
	cn,
	Menu,
	MenuChoice,
	MenuContent,
	MenuLabel,
	MenuSeparator,
	MenuTrigger,
	Popover,
	PopoverContent,
	PopoverTrigger,
	Select,
	SelectContent,
	SelectItem,
	SelectTrigger,
} from "@bittery/ui";
import {
	IconContact,
	IconCreditCard,
	IconFileLock,
	IconKey,
	IconLayoutGrid,
	IconSearch,
	IconSmartphone,
	IconSortDescending,
	IconX,
} from "@bittery/ui/icons";
import type { ComponentType } from "react";
import { useMemo, useState } from "react";

type IconComponent = ComponentType<{ className?: string }>;

export type ItemListCategoryFilter = "all" | ItemCategory;
export type ItemListSortField = "title" | "createdAt" | "updatedAt";
export type ItemListSortDirection = "asc" | "desc";

interface CategoryOption {
	value: ItemListCategoryFilter;
	icon: IconComponent;
	label: (m: ReturnType<typeof useI18n>["m"]) => string;
}

const CATEGORY_OPTIONS: CategoryOption[] = [
	{
		value: "all",
		icon: IconLayoutGrid,
		label: (m) => m.vaults_detail_items_list_filter_category_all(),
	},
	{
		value: "login",
		icon: IconKey,
		label: (m) => m.vaults_detail_items_list_filter_category_logins(),
	},
	{
		value: "secure-note",
		icon: IconFileLock,
		label: (m) => m.vaults_detail_items_list_filter_category_secure_notes(),
	},
	{
		value: "credit-card",
		icon: IconCreditCard,
		label: (m) => m.vaults_detail_items_list_filter_category_credit_cards(),
	},
	{
		value: "identity",
		icon: IconContact,
		label: (m) => m.vaults_detail_items_list_filter_category_identities(),
	},
	{
		value: "totp",
		icon: IconSmartphone,
		label: (m) => m.vaults_detail_items_list_filter_category_totp(),
	},
];

const DEFAULT_CATEGORY_OPTION = CATEGORY_OPTIONS[0]!;

interface VaultItemListControlsProps {
	categoryFilter: ItemListCategoryFilter;
	onCategoryFilterChange: (value: ItemListCategoryFilter) => void;
	searchQuery: string;
	onSearchQueryChange: (value: string) => void;
	sortField: ItemListSortField;
	onSortFieldChange: (value: ItemListSortField) => void;
	sortDirection: ItemListSortDirection;
	onSortDirectionChange: (value: ItemListSortDirection) => void;
}

export function VaultItemListControls({
	categoryFilter,
	onCategoryFilterChange,
	searchQuery,
	onSearchQueryChange,
	sortField,
	onSortFieldChange,
	sortDirection,
	onSortDirectionChange,
}: VaultItemListControlsProps) {
	const { m } = useI18n();
	const [isSearchOpen, setIsSearchOpen] = useState(false);

	const selectedCategory = useMemo(
		() =>
			CATEGORY_OPTIONS.find((option) => option.value === categoryFilter) ??
			DEFAULT_CATEGORY_OPTION,
		[categoryFilter],
	);

	return (
		<div className="flex h-9 shrink-0 items-center justify-between gap-1 border-b px-2">
			<Select
				value={categoryFilter}
				onValueChange={(value) =>
					onCategoryFilterChange(value as ItemListCategoryFilter)
				}
			>
				<SelectTrigger className="h-7 w-auto min-w-0 max-w-44 gap-1 rounded-md border-0 bg-transparent px-2 font-medium text-muted-foreground text-sm transition-colors hover:bg-accent hover:text-foreground data-popup-open:bg-accent data-popup-open:text-foreground dark:bg-transparent dark:hover:bg-accent/50 dark:data-popup-open:bg-accent/50 [&>svg]:size-3">
					<div className="flex min-w-0 items-center gap-1.5">
						<selectedCategory.icon className="size-3.5 shrink-0" />
						<span className="truncate">{selectedCategory.label(m)}</span>
					</div>
				</SelectTrigger>
				<SelectContent className="w-52">
					{CATEGORY_OPTIONS.map((option) => (
						<SelectItem key={option.value} value={option.value}>
							<div className="flex items-center gap-2">
								<option.icon className="size-3.5" />
								<span>{option.label(m)}</span>
							</div>
						</SelectItem>
					))}
				</SelectContent>
			</Select>

			<div className="flex items-center gap-0.5">
				<Popover open={isSearchOpen} onOpenChange={setIsSearchOpen}>
					<PopoverTrigger
						render={
							<Button
								variant="quiet"
								className={cn(
									"size-7 rounded-md p-0 data-popup-open:bg-accent data-popup-open:text-foreground dark:data-popup-open:bg-accent/50",
									searchQuery && "bg-accent text-foreground dark:bg-accent/50",
								)}
								aria-label={m.vaults_detail_items_list_search_toggle()}
							/>
						}
					>
						<IconSearch className="size-3.5" />
					</PopoverTrigger>
					<PopoverContent
						align="end"
						className="w-64 overflow-hidden p-0"
						sideOffset={6}
					>
						<div className="flex h-9 items-center gap-2 px-3">
							<IconSearch className="size-3.5 shrink-0 text-muted-foreground" />
							<input
								// biome-ignore lint/a11y/noAutofocus: the person has just opened the search
								autoFocus
								value={searchQuery}
								onChange={(event) => onSearchQueryChange(event.target.value)}
								placeholder={m.vaults_detail_items_list_search_placeholder()}
								className="h-full w-full min-w-0 bg-transparent text-sm outline-none placeholder:text-muted-foreground"
							/>
							{searchQuery ? (
								<button
									type="button"
									onClick={() => onSearchQueryChange("")}
									aria-label={m.vaults_detail_items_list_search_clear()}
									className="grid size-5 shrink-0 place-items-center rounded-sm text-muted-foreground transition-colors hover:bg-overlay hover:text-foreground"
								>
									<IconX className="size-3.5" />
								</button>
							) : null}
						</div>
					</PopoverContent>
				</Popover>

				<Menu>
					<MenuTrigger
						render={
							<Button
								variant="quiet"
								className="size-7 rounded-md p-0 data-popup-open:bg-accent data-popup-open:text-foreground dark:data-popup-open:bg-accent/50"
								aria-label={m.vaults_detail_items_list_sort_toggle()}
							/>
						}
					>
						<IconSortDescending className="size-3.5" />
					</MenuTrigger>
					<MenuContent align="end" className="w-48">
						<MenuLabel>
							{m.vaults_detail_items_list_sort_menu_label()}
						</MenuLabel>
						<MenuChoice
							value={sortField}
							onChange={onSortFieldChange}
							options={[
								{
									value: "title",
									label: m.vaults_detail_items_list_sort_field_title(),
								},
								{
									value: "createdAt",
									label: m.vaults_detail_items_list_sort_field_created_at(),
								},
								{
									value: "updatedAt",
									label: m.vaults_detail_items_list_sort_field_updated_at(),
								},
							]}
						/>
						<MenuSeparator />
						<MenuLabel>
							{m.vaults_detail_items_list_sort_direction_label()}
						</MenuLabel>
						<MenuChoice
							value={sortDirection}
							onChange={onSortDirectionChange}
							options={[
								{
									value: "asc",
									label: m.vaults_detail_items_list_sort_direction_asc(),
								},
								{
									value: "desc",
									label: m.vaults_detail_items_list_sort_direction_desc(),
								},
							]}
						/>
					</MenuContent>
				</Menu>
			</div>
		</div>
	);
}

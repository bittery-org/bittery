import { useI18n } from "@bittery/i18n/react";
import {
	cn,
	FoundText,
	foundPieces,
	Row,
	type RowCard,
	type RowPlace,
} from "@bittery/ui";
import { IconClock, IconStar } from "@bittery/ui/icons";
import { memo } from "react";
import { VaultSign } from "../vaults/vault-look";
import { VaultName } from "../vaults/vault-name";
import { ItemTile } from "./item-tile";
import { type Item, useItems } from "./items-provider";
import { QuickCopies } from "./quick-copy";

/** From here on the name of the Vault says more than its sign. */
const MANY_VAULTS = 8;

/** The widths of the columns: in a list of everything, inside one Vault, and among the hits of a search. */
const columns = {
	list: "grid-cols-[var(--spacing-tile)_minmax(0,1fr)_minmax(0,0.95fr)_minmax(6.5rem,0.8fr)]",
	vault:
		"grid-cols-[var(--spacing-tile)_minmax(0,0.75fr)_minmax(0,1.35fr)_minmax(0,0.55fr)]",
	found:
		"grid-cols-[var(--spacing-tile)_minmax(0,0.75fr)_minmax(0,1fr)_minmax(0,1.25fr)]",
	foundInVault:
		"grid-cols-[var(--spacing-tile)_minmax(0,0.85fr)_minmax(0,1.2fr)_minmax(0,0.9fr)]",
} as const;

interface ItemRowProps extends RowPlace {
	item: Item;
	where: keyof typeof columns;
	onOpen: (itemId: string) => void;
	card: RowCard | null;
	letter?: string;
	/** What somebody types into the search. The letters are bright in the name. */
	query?: string;
	/** Why it was found, if not even its name says so. */
	reason?: React.ReactNode;
	isSelected?: boolean;
	isBest?: boolean;
}

/** An Item in a list. Only what has changed is drawn again, so 60 rows cost nothing while typing. */
export const ItemRow = memo(function ItemRow({
	item,
	where,
	onOpen,
	card,
	letter,
	query = "",
	reason,
	isSelected,
	isBest,
	...rowPlace
}: ItemRowProps) {
	const { m } = useI18n();
	const { names, vaultById, vaults } = useItems();
	const vault = vaultById.get(item.vaultId);
	const isInVault = where === "vault" || where === "foundInVault";
	const hasManyVaults = vaults.length > MANY_VAULTS;
	const detail = names.detail(item);
	const isInName =
		query !== "" &&
		foundPieces(item.title, query).some(({ isFound }) => isFound);
	return (
		<Row
			id={item.id}
			testId="item-row"
			{...rowPlace}
			picture={<ItemTile item={item} />}
			title={
				query ? <FoundText query={query}>{item.title}</FoundText> : item.title
			}
			titleText={item.title}
			letter={letter}
			isSelected={isSelected}
			onOpen={() => (card ? card.onClose() : onOpen(item.id))}
			card={card}
			columns={cn(columns[where], "pr-19 phone:pr-inset")}
			className={cn(
				isSelected !== undefined && "[&_h3]:font-quiet",
				// The letters that were found are bright, so the others step back.
				!isSelected && isInName && "[&_h3]:text-ink-soft",
			)}
			marks={
				<>
					{hasManyVaults && !isInVault && vault && !item.unsaved && (
						<span className="hidden min-w-0 shrink-[1000] truncate font-normal text-ink-soft text-small phone:inline">
							{vault.name}
						</span>
					)}
					{item.favorite && (
						<IconStar
							role="img"
							aria-label={m.item_favorite()}
							className="size-3 fill-ink-quiet stroke-none"
						/>
					)}
					{item.runtimeStatus === "pending" && (
						<span
							title={m.vaults_detail_items_status_pending()}
							data-testid="item-status-pending"
						>
							<IconClock className="size-3 text-ink-quiet" />
						</span>
					)}
				</>
			}
			detail={
				<span className="phone:flex phone:h-4.5 phone:flex-wrap phone:gap-x-2.5 phone:overflow-hidden">
					<span className="phone:max-w-full phone:truncate">
						{reason ?? <FoundText query={query}>{detail}</FoundText>}
					</span>
					{!isInVault && !hasManyVaults && vault && !item.unsaved && (
						<span className="hidden h-4.5 min-w-0 flex-1 flex-wrap gap-x-1.5 overflow-hidden phone:flex">
							<VaultSign vault={vault} className="my-0.5 size-3.5" />
							<span className="whitespace-nowrap">
								<FoundText query={query}>{vault.name}</FoundText>
							</span>
						</span>
					)}
				</span>
			}
			place={
				item.unsaved || item.ownVersion ? (
					<span className="text-danger-ink" data-testid="item-status-unsaved">
						{m.unsaved_status()}
					</span>
				) : isInVault ? (
					<span className="truncate">{names.other(item)}</span>
				) : (
					vault && (
						<>
							<VaultSign vault={vault} />
							<VaultName vault={vault} query={query} />
						</>
					)
				)
			}
			actions={<QuickCopies item={item} isBest={isBest} />}
		/>
	);
});

import { useI18n } from "@bittery/i18n/react";
import {
	Avatar,
	cn,
	FoundText,
	Row,
	type RowCard,
	TagDot,
	Tile,
} from "@bittery/ui";
import { IconChevronRight, IconSearch } from "@bittery/ui/icons";
import { ItemRow } from "../items/item-row";
import { ItemTile } from "../items/item-tile";
import { useItems } from "../items/items-provider";
import { teamRoleName } from "../team/person-words";
import { ShortForm } from "../vaults/short-form";
import { VaultSign } from "../vaults/vault-look";
import type { Entry } from "./sections";

/** An Item among the hits, or anything else that leads somewhere. */
export function ResultRow({
	entry,
	query,
	isSelected,
	isBest,
	card,
	onOpenItem,
	onActivate,
}: {
	entry: Entry;
	query: string;
	isSelected: boolean;
	isBest: boolean;
	card: RowCard | null;
	onOpenItem: (itemId: string) => void;
	onActivate: () => void;
}) {
	const { m } = useI18n();
	const { tagColor } = useItems();
	if (entry.kind === "item") {
		const { item, reason } = entry;
		return (
			<ItemRow
				item={item}
				where={entry.where}
				onOpen={onOpenItem}
				card={card}
				query={query}
				reason={
					reason && (
						<>
							{reason.before}
							<mark className="bg-transparent font-semibold text-ink">
								{reason.found}
							</mark>
							{reason.after}
						</>
					)
				}
				isSelected={isSelected}
				isBest={isBest}
			/>
		);
	}
	const go = (word: string) => (
		<span className="flex items-center gap-2 font-medium text-ink-soft group-hover/row:text-ink">
			{word}
			<IconChevronRight className="size-3.5 text-ink-quiet" />
		</span>
	);
	const { name, picture, detail, end } = (() => {
		switch (entry.kind) {
			case "vault":
				return {
					name: entry.vault.name,
					picture: (
						<VaultSign vault={entry.vault} look="tile" className="size-tile" />
					),
					detail:
						entry.count === 1
							? m.items_count_one()
							: m.items_count({ count: entry.count }),
					end: isBest ? (
						go(m.open())
					) : (
						<IconChevronRight className="size-3.5" />
					),
				};
			case "tag":
				return {
					name: entry.tag,
					picture: (
						<Tile
							name={entry.tag}
							sign={<TagDot color={tagColor(entry.tag)} className="size-2.5" />}
						/>
					),
					detail: m.tag(),
				};
			case "person":
				return {
					name: entry.person.name,
					picture: <Avatar name={entry.person.name} />,
					detail: entry.person.email,
					end: (
						<span className="flex items-center gap-2">
							{teamRoleName[entry.person.role](m)}
							<IconChevronRight className="size-3.5" />
						</span>
					),
				};
			case "command":
				return {
					name: entry.command.label,
					picture: (
						<Tile name={entry.command.label} sign={<entry.command.Sign />} />
					),
				};
			case "deleted":
				return {
					name: entry.item.title,
					picture: <ItemTile item={entry.item} />,
					end: go(entry.canRestore ? m.restore() : m.ui_show()),
				};
			case "elsewhere":
				return {
					name:
						entry.count === 1
							? m.search_elsewhere_one()
							: m.search_elsewhere_count({ count: entry.count }),
					picture: <Tile name="" sign={<IconSearch />} />,
					end: go(m.ui_show()),
				};
		}
	})();
	const isMeant = entry.kind === "vault" && isBest;
	return (
		<Row
			id={entry.id}
			picture={picture}
			title={
				<>
					<FoundText query={query}>{name}</FoundText>
					{entry.kind === "vault" && entry.isNamed && entry.vault.shortForm && (
						<ShortForm isFound>{entry.vault.shortForm}</ShortForm>
					)}
				</>
			}
			titleText={name}
			detail={detail}
			// The same room at the end of each, whatever stands there.
			columns="grid-cols-[var(--spacing-tile)_minmax(0,1fr)_minmax(0,1.12fr)_minmax(4rem,auto)]"
			actions={
				<span className="pointer-events-none col-start-4 justify-self-end text-ink-quiet text-small phone:col-start-3">
					{end}
				</span>
			}
			isSelected={isSelected}
			onOpen={onActivate}
			className={cn(
				"[&_h3]:font-quiet",
				!isSelected && "[&_h3]:text-ink-soft",
				// Somebody has typed the name of this Vault: one large row, and Enter goes there.
				isMeant &&
					"[--spacing-row:3.75rem] [&_[data-travels=picture]]:-m-1 [&_[data-travels=picture]]:[--spacing-tile:2.25rem] [&_h3]:font-semibold [&_h3]:text-ink [&_h3]:text-lead phone:rounded-box phone:bg-key phone:shadow-key",
			)}
		/>
	);
}

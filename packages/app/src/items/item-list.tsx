import type { UnreadableItem } from "@bittery/client-runtime/protocol";
import { useI18n } from "@bittery/i18n/react";
import {
	CardList,
	cn,
	GroupWord,
	LongPaper,
	Menu,
	MenuChoice,
	MenuContent,
	MenuTrigger,
	Paper,
	RowGroup,
} from "@bittery/ui";
import {
	IconChevronDown,
	IconChevronRight,
	IconTriangleAlert,
} from "@bittery/ui/icons";
import { Link, useLocation } from "@tanstack/react-router";
import { Fragment, useMemo } from "react";
import { useFrame } from "../frame/frame-context";
import { VaultSign } from "../vaults/vault-look";
import { arrange, letterOf, type Sorting } from "./arrange";
import { useItemCards } from "./item-card";
import { ItemRow } from "./item-row";
import { type Item, useItems } from "./items-provider";
import { useArrival, useSorting } from "./sorting";
import { timeWord } from "./time-word";

/** So few are in sight at once, and nobody has to sort them. */
const WORTH_SORTING = 4;

interface ItemListProps {
	items: readonly Item[];
	/** Items of which only the existence is known. */
	unreadable?: readonly UnreadableItem[];
	/** Inside one Vault, its name stands above and not in each row. */
	where: "list" | "vault";
	/** Something else stands above the list, so the choice of the order needs a line of its own. */
	hasFilter?: boolean;
}

/** Items in groups. Each opens where it stands. */
export function ItemList({
	items,
	unreadable = [],
	where,
	hasFilter = false,
}: ItemListProps) {
	const { m } = useI18n();
	const { items: all, vaults, sortedVaults, vaultById } = useItems();
	const { focusSearch } = useFrame();
	const { openId, view, open, close, cardOf } = useItemCards();
	const [sorting, setSorting] = useSorting(where, {
		items: all.length,
		vaults: vaults.length,
	});
	const pathname = useLocation({ select: (location) => location.pathname });
	const arrival = useArrival(items, `${pathname}:${sorting}`);
	// biome-ignore lint/correctness/useExhaustiveDependencies: `arrival` answers the same for the same Items
	const { groups, hasHeadings, usedVaults } = useMemo(
		() =>
			arrange(items, {
				sorting: where === "vault" && sorting === "vault" ? "name" : sorting,
				vaultIds: sortedVaults.map(({ id }) => id),
				...arrival,
				timeWord,
				neverWord: m.used_never(),
			}),
		[items, sorting, sortedVaults, where, m],
	);

	const paper = (
		entries: readonly Item[],
		label: string,
		isInVault: boolean,
	) => (
		<LongPaper
			aria-label={label}
			entries={entries}
			openIndex={
				openId === null ? -1 : entries.findIndex(({ id }) => id === openId)
			}
		>
			{(item, index, place) => (
				<ItemRow
					key={item.id}
					{...place}
					item={item}
					where={isInVault ? "vault" : "list"}
					onOpen={open}
					card={cardOf(item)}
					letter={
						!hasHeadings &&
						sorting === "name" &&
						letterOf(item) !== (index > 0 && letterAt(entries, index - 1))
							? letterOf(item)
							: undefined
					}
				/>
			)}
		</LongPaper>
	);

	return (
		<CardList
			openId={openId}
			view={view}
			onClose={close}
			onLeaveTop={focusSearch}
			className="relative"
		>
			{items.length > WORTH_SORTING && (
				<SortLine
					count={items.length}
					isAboveHeading={hasHeadings && !hasFilter}
					hasCount={!hasHeadings}
					sorting={sorting}
					onChange={setSorting}
					canGroupByVault={where === "list"}
				/>
			)}
			{!hasHeadings
				? paper(
						items.length > 0 ? (groups[0]?.items ?? []) : [],
						m.items(),
						where === "vault",
					)
				: groups.map((group, index) => {
						const vault = sorting === "vault" && vaultById.get(group.key);
						const word = sorting === "vault" ? m.vault() : group.key;
						return (
							<Fragment key={group.key}>
								{usedVaults > 0 && index === usedVaults && <OtherVaults />}
								<RowGroup
									heading={
										vault ? (
											<VaultHeading vault={vault} />
										) : (
											<GroupWord>{word}</GroupWord>
										)
									}
								>
									{paper(
										group.items,
										vault ? vault.name : word,
										Boolean(vault) || where === "vault",
									)}
								</RowGroup>
							</Fragment>
						);
					})}
			{unreadable.length > 0 && (
				<Paper className="mt-3">
					{unreadable.map((item) => (
						<li
							key={item.itemId}
							data-testid="item-unreadable"
							className="flex h-row items-center gap-mid px-inset text-ink-soft"
						>
							<span className="grid size-tile place-items-center">
								<IconTriangleAlert />
							</span>
							{m.vaults_detail_items_unreadable()}
						</li>
					))}
				</Paper>
			)}
		</CardList>
	);
}

const letterAt = (entries: readonly Item[], index: number) => {
	const item = entries[index];
	return item && letterOf(item);
};

/** From here on nothing was used on this Device. */
function OtherVaults() {
	const { m } = useI18n();
	return (
		<p className="mt-7 flex h-6 items-center px-inset font-medium text-ink-quiet text-tiny">
			{m.vaults_others()}
		</p>
	);
}

function VaultHeading({
	vault,
}: {
	vault: Parameters<typeof VaultSign>[0]["vault"] & {
		id: string;
		name: string;
	};
}) {
	const { m } = useI18n();
	return (
		<Link
			to="/vaults/$vaultId"
			params={{ vaultId: vault.id }}
			title={m.vault_open()}
			className="flex h-8 min-w-0 items-center gap-2.5 rounded-full pr-2 pl-inset transition-colors hover:bg-hover phone:h-11 [&>.lucide]:-ml-1.5 [&>.lucide]:size-3.5 [&>.lucide]:text-ink-quiet"
		>
			<VaultSign vault={vault} className="phone:size-4.5" />
			<span className="truncate">{vault.name}</span>
			<IconChevronRight />
		</Link>
	);
}

function SortLine({
	count,
	isAboveHeading,
	hasCount,
	sorting,
	onChange,
	canGroupByVault,
}: {
	count: number;
	/** It shares the line of the first heading. */
	isAboveHeading: boolean;
	hasCount: boolean;
	sorting: Sorting;
	onChange: (sorting: Sorting) => void;
	canGroupByVault: boolean;
}) {
	const { m } = useI18n();
	const options = [
		...(canGroupByVault
			? [{ value: "vault" as const, label: m.sort_by_vault() }]
			: []),
		{ value: "used" as const, label: m.sort_by_use() },
		{ value: "name" as const, label: m.sort_by_name() },
		{ value: "changed" as const, label: m.sort_by_change() },
	];
	const label =
		options.find(({ value }) => value === sorting)?.label ?? m.sort_by_name();
	return (
		<div
			data-moves
			className={cn(
				"steps-back pointer-events-none relative z-5 flex items-center justify-end text-ink-quiet",
				isAboveHeading
					? "-mb-10 h-10 phone:-mb-11 phone:h-11"
					: "mt-1.5 mb-1 h-8 phone:h-9",
			)}
		>
			{hasCount && (
				<p className="flex-1 pl-inset font-medium text-tiny tabular-nums">
					{count === 1 ? m.items_count_one() : m.items_count({ count })}
				</p>
			)}
			<Menu>
				<MenuTrigger
					aria-label={m.sort_current({ sorting: label })}
					title={m.sort()}
					className="finger pointer-events-auto mr-0.5 inline-flex h-7 items-center gap-1.5 whitespace-nowrap rounded-full px-2.5 text-small transition-colors hover:bg-hover hover:text-ink data-popup-open:bg-hover data-popup-open:text-ink phone:h-10 [&_.lucide]:size-3.5"
				>
					{label}
					<IconChevronDown />
				</MenuTrigger>
				<MenuContent>
					<MenuChoice value={sorting} onChange={onChange} options={options} />
				</MenuContent>
			</Menu>
		</div>
	);
}

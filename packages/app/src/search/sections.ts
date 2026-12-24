import type { RuntimeVaultOption } from "@bittery/client-runtime/presentation";
import { useI18n } from "@bittery/i18n/react";
import { fits, plain } from "@bittery/ui";
import { useMemo, useState } from "react";
import { kindName } from "../items/item-card";
import { type Item, useItems } from "../items/items-provider";
import { type Command, findCommands, useCommands } from "./commands";
import { type ItemHit, ItemSearch } from "./find-items";

/** More than this nobody reads. Another letter helps more. */
const MOST_HITS = 60;
const MOST_VAULTS = 6;
const MOST_TAGS = 3;
const MOST_DELETED = 3;

/** One row among the hits. */
export type Entry =
	| { kind: "item"; id: string; hit: ItemHit; where: "found" | "foundInVault" }
	| { kind: "vault"; id: string; vault: RuntimeVaultOption; count: number }
	| { kind: "tag"; id: string; tag: string }
	| { kind: "command"; id: string; command: Command }
	| { kind: "deleted"; id: string; item: Item }
	| { kind: "elsewhere"; id: string; count: number };

interface Section {
	title: string | null;
	entries: Entry[];
	/** How many more hits there are than rows. */
	more?: number;
}

/** Puts the hits in sections. What somebody probably means stands on top. */
export function useSections(query: string, vaultId: string | undefined) {
	const { m } = useI18n();
	const { items, listedItems, trashedItems, sortedVaults, tags, vaultById } =
		useItems();
	const commands = useCommands();
	const [wideFor, setWideFor] = useState<string | null>(null);
	const search = useMemo(
		() =>
			new ItemSearch(listedItems, {
				vaultName: (item) => vaultById.get(item.vaultId)?.name ?? "",
				kindName: (item) => kindName[item.category](m),
			}),
		[listedItems, vaultById, m],
	);
	const hits = useMemo(() => search.find(query), [search, query]);
	const near = useMemo(
		() => (query && hits.length === 0 ? search.near(query) : []),
		[search, query, hits],
	);
	const small = plain(query);
	const item =
		(where: "found" | "foundInVault") =>
		(hit: ItemHit): Entry => ({ kind: "item", id: hit.item.id, hit, where });

	const vaults = query
		? sortedVaults
				.filter((vault) => vault.id !== vaultId && fits(vault.name, query))
				.sort(
					(a, b) =>
						Number(plain(b.name).startsWith(small)) -
						Number(plain(a.name).startsWith(small)),
				)
				.slice(0, MOST_VAULTS)
		: [];
	const foundTags =
		small.length > 1
			? tags.filter((tag) => plain(tag).startsWith(small)).slice(0, MOST_TAGS)
			: [];
	const places: Section = {
		title:
			vaults.length > 1
				? m.vaults()
				: vaults.length === 1
					? m.vault()
					: m.tags(),
		entries: [
			...vaults.map(
				(vault): Entry => ({
					kind: "vault",
					id: `vault:${vault.id}`,
					vault,
					count: items.filter((each) => each.vaultId === vault.id).length,
				}),
			),
			...foundTags.map(
				(tag): Entry => ({ kind: "tag", id: `tag:${tag}`, tag }),
			),
		],
	};
	const isPlaceMeant =
		vaults.some((vault) => plain(vault.name).startsWith(small)) ||
		(places.entries.length > 0 &&
			!hits.some((hit) => fits(hit.item.title, query)));

	const here = vaultId
		? hits.filter((hit) => hit.item.vaultId === vaultId)
		: [];
	const away = vaultId
		? hits.filter((hit) => hit.item.vaultId !== vaultId)
		: hits;
	const isWide = wideFor === query;
	const only = away[0]?.item.vaultId;
	const areInOneVault =
		!vaultId &&
		away.length > 1 &&
		away.every((hit) => hit.item.vaultId === only);
	const vaultName = (id: string | undefined) =>
		(id && vaultById.get(id)?.name) || "";

	const awaySection: Section =
		here.length > 0 && away.length > 0 && !isWide
			? {
					title: null,
					entries: [{ kind: "elsewhere", id: "elsewhere", count: away.length }],
				}
			: {
					title: vaultId
						? m.search_elsewhere()
						: areInOneVault && !isPlaceMeant
							? m.search_in({ vault: vaultName(only) })
							: hits.length === 1
								? m.items_count_one()
								: m.items_count({ count: hits.length }),
					entries: away
						.slice(0, MOST_HITS)
						.map(item(areInOneVault ? "foundInVault" : "found")),
					more: away.length - MOST_HITS,
				};
	const deleted =
		small.length > 1
			? trashedItems
					.filter((each) => fits(each.title, query))
					.slice(0, MOST_DELETED)
			: [];
	const sections: Section[] = [
		{
			title: m.search_in({ vault: vaultName(vaultId) }),
			entries: here.slice(0, MOST_HITS).map(item("foundInVault")),
			more: here.length - MOST_HITS,
		},
		...(isPlaceMeant ? [places] : []),
		awaySection,
		...(isPlaceMeant ? [] : [places]),
		{
			title: query ? m.search_also() : m.search_commands(),
			entries: findCommands(commands, query).map(
				(command): Entry => ({
					kind: "command",
					id: `command:${command.id}`,
					command,
				}),
			),
		},
		{
			title: m.search_deleted(),
			entries: deleted.map(
				(each): Entry => ({
					kind: "deleted",
					id: `deleted:${each.id}`,
					item: each,
				}),
			),
		},
	];
	const found = sections.filter(({ entries }) => entries.length > 0);
	const isGuess = found.length === 0 && near.length > 0;
	const guess: Section = {
		title: m.search_did_you_mean({ query }),
		entries: near.map((each) => item("found")({ item: each })),
	};
	return {
		sections: isGuess ? [guess] : found,
		isGuess,
		widen: () => setWideFor(query),
	};
}

import type { RuntimeVaultOption } from "@bittery/client-runtime/presentation";
import { useI18n } from "@bittery/i18n/react";
import { fits, plain } from "@bittery/ui";
import { useLocation } from "@tanstack/react-router";
import { useMemo, useState } from "react";
import { latestFirst } from "../items/arrange";
import { useItemActions } from "../items/item-actions";
import { type Item, useItems } from "../items/items-provider";
import { useArrival } from "../items/sorting";
import { type TeamPerson, useTeam } from "../team/use-team";
import { type Command, findCommands, useCommands } from "./commands";
import { type ItemHit, ItemSearch, lookFor, type Reason } from "./find-items";

/** More than this nobody reads. Another letter helps more. */
const MOST_HITS = 60;
const MOST_RECENT_ITEMS = 3;
const MOST_PEOPLE = 5;

/** One row among the hits. */
export type Entry =
	| {
			kind: "item";
			id: string;
			item: Item;
			reason?: Reason;
			where: "found" | "foundInVault";
	  }
	| {
			kind: "vault";
			id: string;
			vault: RuntimeVaultOption;
			/** Somebody has typed its short form. */
			isNamed: boolean;
			count: number;
	  }
	| { kind: "tag"; id: string; tag: string }
	| { kind: "command"; id: string; command: Command }
	| { kind: "person"; id: string; person: TeamPerson }
	/** Whoever only reads its Vault takes nothing out of the Trash, and is led there. */
	| { kind: "deleted"; id: string; item: Item; canRestore: boolean }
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
	const all = useItems();
	const { countIn, listedItems, vaultById } = all;
	const { canWrite } = useItemActions();
	const commands = useCommands();
	const people = useTeam().data?.members ?? [];
	const isOnTeam =
		useLocation({ select: ({ pathname }) => pathname }) === "/team";
	const [wideFor, setWideFor] = useState<string | null>(null);
	const { usedAt } = useArrival(listedItems, "search");
	const search = useMemo(
		() =>
			new ItemSearch(listedItems, {
				usedAt,
				vaultName: (item) => vaultById.get(item.vaultId)?.name ?? "",
			}),
		[listedItems, usedAt, vaultById],
	);
	const { hits, marked, vaults, tags, deleted, isPlaceMeant, near } = useMemo(
		() => lookFor(query, search, all, vaultId),
		[query, search, all, vaultId],
	);
	const small = plain(query);
	const itemEntry = (item: Item): Entry => ({
		kind: "item",
		id: item.id,
		item,
		where: "found",
	});
	const shownHits = (hits: ItemHit[], where: "found" | "foundInVault") =>
		hits.slice(0, MOST_HITS).map(
			(hit): Entry => ({
				kind: "item",
				id: hit.item.id,
				item: hit.item,
				reason: search.reasonOf(hit, marked),
				where,
			}),
		);

	const places: Section = {
		title:
			vaults.length > 1
				? m.vaults()
				: vaults.length === 1
					? m.vault()
					: m.tags(),
		entries: [
			...vaults.map(
				({ vault, isNamed }): Entry => ({
					kind: "vault",
					id: `vault:${vault.id}`,
					vault,
					isNamed,
					count: countIn.get(vault.id) ?? 0,
				}),
			),
			...tags.map((tag): Entry => ({ kind: "tag", id: `tag:${tag}`, tag })),
		],
	};
	const folk: Section = {
		title: m.search_people(),
		entries:
			small.length > 1
				? people
						.filter(
							({ name, email }) =>
								fits(name, query) || plain(email).startsWith(small),
						)
						.slice(0, MOST_PEOPLE)
						.map((person) => ({
							kind: "person",
							id: `person:${person.userId}`,
							person,
						}))
				: [],
	};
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
	// The Vault above says how many Items it has, so what lies elsewhere has to be said.
	const [meant] = isPlaceMeant && vaults.length === 1 ? vaults : [];
	const outside = meant
		? away.filter((hit) => hit.item.vaultId !== meant.vault.id).length
		: 0;
	const countWord =
		hits.length === 1
			? m.items_count_one()
			: outside > 0 && outside < hits.length
				? m.search_count_outside({ count: hits.length, outside })
				: m.items_count({ count: hits.length });

	const awaySection: Section =
		here.length > 0 && away.length > 0 && !isWide
			? {
					title: null,
					entries: [{ kind: "elsewhere", id: "elsewhere", count: away.length }],
				}
			: {
					title: vaultId
						? m.search_elsewhere()
						: areInOneVault
							? isPlaceMeant
								? m.items()
								: m.search_in({ vault: vaultName(only) })
							: countWord,
					entries: shownHits(away, areInOneVault ? "foundInVault" : "found"),
					more: away.length - MOST_HITS,
				};
	const recent = query
		? []
		: listedItems
				.filter((each) => usedAt(each) !== null)
				.sort((a, b) => latestFirst(usedAt(a), usedAt(b)))
				.slice(0, MOST_RECENT_ITEMS);
	const sections: Section[] = [
		{
			title: m.used_last(),
			entries: recent.map(itemEntry),
		},
		{
			title: m.search_in({ vault: vaultName(vaultId) }),
			entries: shownHits(here, "foundInVault"),
			more: here.length - MOST_HITS,
		},
		...(isOnTeam ? [folk] : []),
		...(isPlaceMeant ? [places] : []),
		awaySection,
		...(isOnTeam ? [] : [folk]),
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
					canRestore: canWrite(each),
				}),
			),
		},
	];
	const found = sections.filter(({ entries }) => entries.length > 0);
	const isGuess = found.length === 0 && near.length > 0;
	const guess: Section = {
		title: m.search_did_you_mean({ query }),
		entries: near.map(itemEntry),
	};
	return {
		sections: isGuess ? [guess] : found,
		isGuess,
		/** What shall be bright in the hits. */
		marked,
		widen: () => setWideFor(query),
	};
}

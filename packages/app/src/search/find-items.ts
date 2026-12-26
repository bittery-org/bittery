import type { RuntimeVaultOption } from "@bittery/client-runtime/presentation";
import { getDomainFromUrl } from "@bittery/shared/favicon";
import type { ItemCategory } from "@bittery/shared/types";
import {
	fits,
	isBegin,
	isEnough,
	lettersApart,
	plain,
	queryWords,
	wordsIn,
	wordsOf,
} from "@bittery/ui";
import { latestFirst } from "../items/arrange";
import type { Item } from "../items/items-provider";
import { hideNumbers } from "../items/steps";

export interface ItemHit {
	item: Item;
	/** Less than 200 if not even its name says why it is one. */
	score: number;
}

/**
 * The place in the notes of an Item where the words stand. Longer numbers are dots: a list shows no door code. A
 * secure note is found without one.
 */
export interface Reason {
	before: string;
	found: string;
	after: string;
}

/** What is read once for each Item, and only again when it has changed. */
interface Index {
	name: string;
	nameWords: string[];
	otherWords: string[];
	/** Notes and fields that are no secret. Those are never searched. */
	text: string;
}

export type Context = {
	usedAt: (item: Item) => string | null;
	vaultName: (item: Item) => string;
};

/** What people call each kind, in both languages. */
const KIND_WORDS: Record<ItemCategory, string> = {
	login: "login zugang",
	"secure-note": "note notiz",
	"credit-card": "credit card kreditkarte karte",
	identity: "identity identität",
	totp: "authenticator one-time code einmalcode",
};

export class ItemSearch {
	private readonly index = new WeakMap<Item, Index>();
	private readonly byName = new Intl.Collator(undefined, { numeric: true });

	constructor(
		private readonly items: readonly Item[],
		private readonly context: Context,
	) {}

	/**
	 * The best first: a name that begins with it, then a word in the name, then everything else. Among equals what was used last. With
	 * `vaultIds` it looks only there, and without a word everything in them is a hit.
	 */
	find(query: string, vaultIds?: ReadonlySet<string>): ItemHit[] {
		const words = queryWords(query).filter((word) => wordsIn(word).length > 0);
		if (words.length === 0 && !vaultIds) return [];
		const hits: ItemHit[] = [];
		for (const item of this.items) {
			if (vaultIds && !vaultIds.has(item.vaultId)) continue;
			const score =
				words.length === 0 ? 100 : scoreOf(this.indexOf(item), words);
			if (score > 0) hits.push({ item, score });
		}
		return hits.sort((a, b) => b.score - a.score || this.byUse(a.item, b.item));
	}

	/** Why it is a hit, if its name does not say so. Asked only for the hits that somebody gets to see. */
	reasonOf({ item, score }: ItemHit, query: string): Reason | undefined {
		return score < 200 &&
			item.category !== "secure-note" &&
			!fits(item.title, query)
			? reasonIn(this.indexOf(item).text, queryWords(query))
			: undefined;
	}

	/** "Did you mean": names that are a slip of the finger away. */
	near(query: string): Item[] {
		const typed = queryWords(query).join(" ");
		if (typed.length < 3) return [];
		const most = typed.length < 5 ? 1 : 2;
		const seen = new Set<string>();
		return this.items
			.map((item) => {
				const { name, nameWords } = this.indexOf(item);
				const words = [
					name,
					...nameWords,
					...wordsOf(this.context.vaultName(item)),
				];
				const distance = Math.min(
					...words.map((word) =>
						Math.min(
							lettersApart(typed, word),
							// Somebody is still typing a longer word.
							word.length > typed.length
								? lettersApart(typed, word.slice(0, typed.length)) + 0.5
								: Number.POSITIVE_INFINITY,
						),
					),
				);
				return { item, distance };
			})
			.filter(({ distance }) => distance <= most)
			.sort((a, b) => a.distance - b.distance || this.byUse(a.item, b.item))
			.flatMap(({ item }) => {
				if (seen.has(item.title)) return [];
				seen.add(item.title);
				return [item];
			})
			.slice(0, 3);
	}

	private byUse(a: Item, b: Item): number {
		const { usedAt } = this.context;
		return (
			latestFirst(usedAt(a), usedAt(b)) || this.byName.compare(a.title, b.title)
		);
	}

	private indexOf(item: Item): Index {
		let index = this.index.get(item);
		if (!index) {
			const website = item.url ? (getDomainFromUrl(item.url) ?? item.url) : "";
			index = {
				name: plain(item.title),
				nameWords: wordsOf(item.title),
				otherWords: wordsOf(
					[
						item.username,
						item.email,
						item.totpAccountName,
						item.totpIssuer,
						website,
						this.context.vaultName(item),
						KIND_WORDS[item.category],
						...item.tags,
					].join(" "),
				),
				text: readableText(item),
			};
			this.index.set(item, index);
		}
		return index;
	}
}

/** More than this nobody looks at. Another letter helps more. */
const MOST_VAULTS = 6;
const MOST_TAGS = 3;
const MOST_DELETED = 3;

type Vault = Pick<
	RuntimeVaultOption,
	"id" | "name" | "shortForm" | "lastUsedAt"
>;

/** What somebody finds with a few letters. */
interface Found<Place> {
	/** The best first. */
	hits: ItemHit[];
	/** What stands in the hits: without the short form that has led to them. */
	marked: string;
	vaults: { vault: Place; isNamed: boolean }[];
	tags: string[];
	deleted: Item[];
	/** Somebody rather means one of the Vaults or tags than an Item. */
	isPlaceMeant: boolean;
	/** "Did you mean", if there is nothing else. */
	near: Item[];
}

/** Core finds the same for a phone. Both read `item-list-cases.json`. */
export function lookFor<Place extends Vault>(
	typed: string,
	search: ItemSearch,
	{
		sortedVaults,
		tags,
		trashedItems,
	}: {
		sortedVaults: readonly Place[];
		tags: readonly string[];
		trashedItems: readonly Item[];
	},
	/** The Vault on the page. Nobody has to be led there. */
	vaultId?: string,
): Found<Place> {
	const query = queryWords(typed).join(" ");
	const isLong = query.length > 1;
	const { vaultIds: named, rest } = readShortForm(query, sortedVaults);
	const inNamed = named.size > 0 ? search.find(rest, named) : [];
	const isInNamed = inNamed.length > 0;
	const hits = isInNamed ? inNamed : search.find(query);

	const begins = (name: string) => plain(name).startsWith(query);
	const vaults = sortedVaults
		.filter(({ id }) => query !== "" && id !== vaultId)
		.filter(({ id, name }) => named.has(id) || fits(name, query))
		.sort(
			(a, b) =>
				Number(named.has(b.id)) - Number(named.has(a.id)) ||
				Number(begins(b.name)) - Number(begins(a.name)) ||
				latestFirst(a.lastUsedAt, b.lastUsedAt),
		)
		.slice(0, MOST_VAULTS);
	const foundTags = tags
		.filter((tag) => isLong && begins(tag))
		.slice(0, MOST_TAGS);
	const deleted = trashedItems
		.filter(({ title }) => isLong && fits(title, query))
		.slice(0, MOST_DELETED);

	const places = vaults.length + foundTags.length;
	return {
		hits,
		marked: isInNamed ? rest : query,
		vaults: vaults.map((vault) => ({ vault, isNamed: named.has(vault.id) })),
		tags: foundTags,
		deleted,
		// The short form alone means the Vault. With another word it means something in it.
		isPlaceMeant:
			named.size > 0 && (rest === "" || isInNamed)
				? rest === "" && vaults.length > 0
				: vaults.some(({ name }) => begins(name)) ||
					(places > 0 && !hits.some(({ item }) => fits(item.title, query))),
		near: hits.length + places + deleted.length === 0 ? search.near(query) : [],
	};
}

/** "ab basic": the Vaults that have one of the words as their short form, and what else was typed. */
export function readShortForm<
	Vault extends { id: string; shortForm: string | null },
>(
	query: string,
	vaults: readonly Vault[],
): { vaultIds: ReadonlySet<string>; rest: string } {
	const words = queryWords(query);
	for (const word of words) {
		const found = vaults.filter(
			({ shortForm }) => shortForm && plain(shortForm) === word,
		);
		if (found.length > 0)
			return {
				vaultIds: new Set(found.map(({ id }) => id)),
				rest: words.filter((other) => other !== word).join(" "),
			};
	}
	return { vaultIds: new Set(), rest: query };
}

function readableText(item: Item): string {
	const fields = (item.customFields ?? [])
		.filter(({ type }) => type !== "password")
		.map(({ label, value }) => `${label} ${value}`);
	return [item.note, item.notes, ...fields]
		.map((part) => part?.trim().replace(/\s+/g, " "))
		.filter(Boolean)
		.join(" · ");
}

function scoreOf(index: Index, words: string[]): number {
	const { name, nameWords, otherWords, text } = index;
	const whole = words.join(" ");
	if (name.startsWith(whole)) return 400;
	if (nameWords.some((word) => word.startsWith(whole))) return 300;
	if (name.includes(whole)) return 290;
	const begins = (list: string[], part: string) =>
		list.some((word) => word.startsWith(part));
	const inName = words.filter((part) => begins(nameWords, part)).length;
	// Whoever types a whole address means all of its words.
	const missing = words.filter((word) =>
		wordsIn(word).some(
			(part) => !begins(nameWords, part) && !begins(otherWords, part),
		),
	);
	if (missing.length === 0) return words.length > 1 ? 200 + inName : 100;
	// The rest may stand in a note, but not all of it if there is only half a word.
	return missing.every((part) => placeIn(text, part) >= 0) ? 50 : 0;
}

/** Where a word begins with this. */
function placeIn(text: string, part: string): number {
	if (!isEnough(part)) return -1;
	const small = plain(text);
	if (small.length !== text.length) return -1;
	for (let at = small.indexOf(part); at >= 0; at = small.indexOf(part, at + 1))
		if (isBegin(small, at)) return at;
	return -1;
}

const LEAD = 14;

function reasonIn(text: string, words: string[]): Reason | undefined {
	for (const word of words) {
		const at = placeIn(text, word);
		if (at < 0) continue;
		const from = at < LEAD ? 0 : text.lastIndexOf(" ", at - 8) + 1;
		return {
			before: (from > 0 ? "… " : "") + hideNumbers(text.slice(from, at)),
			found: text.slice(at, at + word.length),
			after: hideNumbers(text.slice(at + word.length, at + word.length + 60)),
		};
	}
	return undefined;
}

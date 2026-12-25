import { getDomainFromUrl } from "@bittery/shared/favicon";
import { fits, lettersApart, plain, queryWords, wordsOf } from "@bittery/ui";
import { latestFirst } from "../items/arrange";
import type { Item } from "../items/items-provider";
import { hideNumbers } from "../items/steps";

/** A hit, and why it is one if not even its name says so. */
export interface ItemHit {
	item: Item;
	reason?: Reason;
}

/** The place in a note where the words stand. Longer numbers are dots: a list shows no door code. */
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
	kindName: (item: Item) => string;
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
		const words = queryWords(query).filter((word) => /[a-z0-9]/.test(word));
		if (words.length === 0 && !vaultIds) return [];
		const scored: { item: Item; score: number }[] = [];
		for (const item of this.items) {
			if (vaultIds && !vaultIds.has(item.vaultId)) continue;
			const score = words.length === 0 ? 1 : scoreOf(this.indexOf(item), words);
			if (score > 0) scored.push({ item, score });
		}
		return scored
			.sort((a, b) => b.score - a.score || this.byUse(a.item, b.item))
			.map(({ item, score }) => ({
				item,
				...(score < 2 &&
					!fits(item.title, query) && {
						reason: reasonOf(this.indexOf(item).text, words),
					}),
			}));
	}

	/** "Did you mean": names that are a slip of the finger away. */
	near(query: string): Item[] {
		const typed = plain(query.trim());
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
						this.context.kindName(item),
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
		.filter(Boolean)
		.join(" · ")
		.replace(/\s+/g, " ");
}

function scoreOf(index: Index, words: string[]): number {
	const { name, nameWords, otherWords, text } = index;
	const whole = words.join(" ");
	if (name.startsWith(whole)) return 4;
	if (nameWords.some((word) => word.startsWith(whole))) return 3;
	if (name.includes(whole)) return 2.9;
	const begins = (list: string[], part: string) =>
		list.some((word) => word.startsWith(part));
	const inName = words.filter((part) => begins(nameWords, part)).length;
	// Whoever types a whole address means all of its words.
	const missing = words.filter((word) =>
		word
			.split(/[^a-z0-9]+/)
			.filter(Boolean)
			.some((part) => !begins(nameWords, part) && !begins(otherWords, part)),
	);
	if (missing.length === 0) return words.length > 1 ? 2 + inName / 10 : 1;
	// The rest may stand in a note, but not all of it if there is only half a word.
	return missing.every((part) => placeIn(text, part) >= 0) ? 0.5 : 0;
}

/** Where a word of at least three letters begins with this. */
function placeIn(text: string, part: string): number {
	if (part.length < 3) return -1;
	const small = plain(text);
	if (small.length !== text.length) return -1;
	for (let at = small.indexOf(part); at >= 0; at = small.indexOf(part, at + 1))
		if (at === 0 || !/[a-z0-9]/.test(small[at - 1] ?? "")) return at;
	return -1;
}

const LEAD = 14;

function reasonOf(text: string, words: string[]): Reason | undefined {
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

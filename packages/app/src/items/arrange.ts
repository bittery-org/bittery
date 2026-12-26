import { plain } from "@bittery/ui";
import type { Item } from "./items-provider";

export type Sorting = "vault" | "used" | "name" | "changed";

interface ItemGroup {
	/** The Vault, the letter or the time that all of them have in common. */
	key: string;
	items: Item[];
}

interface Arrangement {
	/** Without headings there is one group. */
	groups: ItemGroup[];
	hasHeadings: boolean;
	/** Sorted by Vault, the ones with something used come first. How many these are, if there are others. */
	usedVaults: number;
}

interface Order {
	sorting: Sorting;
	/** The Vaults in the order in which their groups stand. */
	vaultIds: readonly string[];
	/** When an Item was used here and when it was changed, as far as this visit knows. */
	usedAt: (item: Item) => string | null;
	changedAt: (item: Item) => string;
	/** "Today", "In October": what stands above Items of one time. */
	timeWord: (moment: string) => string;
	/** Above Items that nobody has used here. */
	neverWord: string;
}

/** From here on a heading for each letter is worth its place. */
const FEWEST_FOR_HEADINGS = 5;
const FEWEST_PER_LETTER = 3;

/** Puts Items in order and says what stands above them. */
export function arrange(items: readonly Item[], order: Order): Arrangement {
	const { sorting, vaultIds, usedAt, changedAt, timeWord, neverWord } = order;
	const { compare } = new Intl.Collator(undefined, { numeric: true });
	const byName = (a: Item, b: Item) => compare(a.title, b.title);
	const byChange = (a: Item, b: Item) =>
		changedAt(b).localeCompare(changedAt(a)) || byName(a, b);
	const byUse = (a: Item, b: Item) =>
		latestFirst(usedAt(a), usedAt(b)) || byName(a, b);
	const sorted = [...items].sort(
		{ vault: byUse, used: byUse, name: byName, changed: byChange }[sorting],
	);

	const keyOf = (item: Item): string => {
		if (sorting === "vault") return item.vaultId;
		if (sorting === "name") return letterOf(item);
		const moment = sorting === "used" ? usedAt(item) : changedAt(item);
		return moment === null ? neverWord : timeWord(moment);
	};
	const parts = new Map<string, Item[]>();
	for (const item of sorted) {
		const key = keyOf(item);
		const part = parts.get(key);
		if (part) part.push(item);
		else parts.set(key, [item]);
	}
	// The first Item of a Vault is the one that was used last.
	const usedIn = (id: string) => {
		const [first] = parts.get(id) ?? [];
		return first ? usedAt(first) : null;
	};
	const keys =
		sorting === "vault"
			? // An Item stays in its form when somebody takes its Vault away. It comes last then.
				[...new Set([...vaultIds, ...parts.keys()])]
					.filter((id) => parts.has(id))
					.sort((a, b) => latestFirst(usedIn(a), usedIn(b)))
			: [...parts.keys()];
	const used =
		sorting === "vault" ? keys.filter((id) => usedIn(id) !== null).length : 0;
	const hasHeadings =
		sorting === "vault" ||
		(items.length >= FEWEST_FOR_HEADINGS &&
			keys.length > 1 &&
			(sorting === "changed" ||
				items.length >= FEWEST_PER_LETTER * keys.length));
	return {
		hasHeadings,
		usedVaults: used < keys.length ? used : 0,
		groups: hasHeadings
			? keys.map((key) => ({ key, items: parts.get(key) ?? [] }))
			: [{ key: "", items: sorted }],
	};
}

/** What was never used comes last. */
export const latestFirst = (a: string | null, b: string | null): number =>
	(b ?? "").localeCompare(a ?? "");

const TWO_LETTERS: Record<string, string> = { æ: "a", œ: "o", ß: "s" };

export function letterOf(item: Item): string {
	const [first = ""] = plain(item.title.trim());
	if (!/\p{Alphabetic}/u.test(first)) return "#";
	return (TWO_LETTERS[first] ?? first).toUpperCase();
}

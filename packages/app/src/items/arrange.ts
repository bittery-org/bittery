import { plain } from "@bittery/ui";
import type { Item } from "./items-provider";

export type Sorting = "vault" | "name" | "changed";

export interface ItemGroup {
	/** The Vault, the letter or the time that all of them have in common. */
	key: string;
	items: Item[];
}

export interface Arrangement {
	/** Without headings there is one group. */
	groups: ItemGroup[];
	hasHeadings: boolean;
}

interface Order {
	sorting: Sorting;
	/** The Vaults in the order in which their groups stand. */
	vaultIds: readonly string[];
	/** When an Item was changed, as far as this visit knows. */
	changedAt: (item: Item) => string;
	/** "Today", "In October": what stands above Items of one time. */
	timeWord: (changedAt: string) => string;
}

/** From here on a heading for each letter is worth its place. */
const FEWEST_FOR_HEADINGS = 5;
const FEWEST_PER_LETTER = 3;

/** Puts Items in order and says what stands above them. */
export function arrange(items: readonly Item[], order: Order): Arrangement {
	const { sorting, vaultIds, changedAt, timeWord } = order;
	const { compare } = new Intl.Collator(undefined, { numeric: true });
	const byName = (a: Item, b: Item) => compare(a.title, b.title);
	const byChange = (a: Item, b: Item) =>
		changedAt(b).localeCompare(changedAt(a)) || byName(a, b);
	const sorted = [...items].sort(sorting === "changed" ? byChange : byName);

	const parts = new Map<string, Item[]>();
	for (const item of sorted) {
		const key =
			sorting === "vault"
				? item.vaultId
				: sorting === "name"
					? letterOf(item)
					: timeWord(changedAt(item));
		const part = parts.get(key);
		if (part) part.push(item);
		else parts.set(key, [item]);
	}
	const keys =
		sorting === "vault"
			? vaultIds.filter((id) => parts.has(id))
			: [...parts.keys()];
	const hasHeadings =
		sorting === "vault" ||
		(items.length >= FEWEST_FOR_HEADINGS &&
			keys.length > 1 &&
			(sorting === "changed" ||
				items.length >= FEWEST_PER_LETTER * keys.length));
	return {
		hasHeadings,
		groups: hasHeadings
			? keys.map((key) => ({ key, items: parts.get(key) ?? [] }))
			: [{ key: "", items: sorted }],
	};
}

export function letterOf(item: Item): string {
	const first = plain(item.title.trim()).charAt(0);
	return /[a-z]/.test(first) ? first.toUpperCase() : "#";
}

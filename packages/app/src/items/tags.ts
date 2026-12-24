/** Every tag once, the most used first. */
export function rankTags(
	items: readonly { readonly tags?: readonly string[] }[],
): string[] {
	const uses = new Map<string, number>();
	for (const item of items)
		for (const tag of item.tags ?? []) uses.set(tag, (uses.get(tag) ?? 0) + 1);
	return [...uses]
		.sort(([a, x], [b, y]) => y - x || a.localeCompare(b))
		.map(([tag]) => tag);
}

/**
 * The most used tags get the first colours, and a new one gets the next. A tag keeps its colour until
 * the app is unlocked again: nothing says it to another Device yet.
 */
export class TagColors {
	private readonly colors = new Map<string, number>();

	add(ranked: readonly string[]) {
		for (const tag of ranked)
			if (!this.colors.has(tag)) this.colors.set(tag, this.colors.size);
	}

	of(tag: string): number {
		return this.colors.get(tag) ?? 0;
	}
}

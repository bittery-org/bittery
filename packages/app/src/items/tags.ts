/** Every tag once, the most used first. */
export function rankTags(
	items: readonly { readonly tags?: readonly string[] }[],
): string[] {
	const uses = new Map<string, number>();
	for (const item of items)
		for (const tag of item.tags ?? []) uses.set(tag, (uses.get(tag) ?? 0) + 1);
	const { compare } = new Intl.Collator(undefined, { numeric: true });
	return [...uses]
		.sort(([a, x], [b, y]) => y - x || compare(a, b))
		.map(([tag]) => tag);
}

/** A tag has the colour of its name, so it is the same on every Device and with every Vault. */
export function tagColor(tag: string): number {
	let sum = 0;
	for (const sign of tag.trim().toLowerCase())
		sum = (sum * 131 + (sign.codePointAt(0) ?? 0)) >>> 0;
	return sum;
}

import { useMemo } from "react";

/** Every tag of these Items once, in alphabetical order. */
export function useAvailableTags(
	items: readonly { readonly tags?: readonly string[] }[],
): string[] {
	return useMemo(
		() => [...new Set(items.flatMap((item) => item.tags ?? []))].sort(),
		[items],
	);
}

import { type Choice, TagDot } from "@bittery/ui";

/** The order of the alphabet, wherever tags of an Item stand beside each other. */
export const inOrder = (tags: readonly string[]) =>
	[...tags].sort((a, b) => a.localeCompare(b));

/** Tags as somebody chooses them. */
export const tagChoices = (
	tags: readonly string[],
	tagColor: (tag: string) => number,
): Choice[] =>
	inOrder(tags).map((tag) => ({
		value: tag,
		label: tag,
		sign: <TagDot color={tagColor(tag)} className="mx-1" />,
	}));

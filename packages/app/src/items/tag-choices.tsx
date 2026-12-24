import { type Choice, TagDot } from "@bittery/ui";

/** Tags as somebody chooses them, in the order of the alphabet. */
export const tagChoices = (
	tags: readonly string[],
	tagColor: (tag: string) => number,
): Choice[] =>
	[...tags]
		.sort((a, b) => a.localeCompare(b))
		.map((tag) => ({
			value: tag,
			label: tag,
			sign: <TagDot color={tagColor(tag)} className="mx-1" />,
		}));

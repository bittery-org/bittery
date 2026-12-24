import { useI18n } from "@bittery/i18n/react";
import { Button, ChosenManyField, FieldGroup, ManyChooser } from "@bittery/ui";
import { IconPlus, IconTag } from "@bittery/ui/icons";
import { useMemo } from "react";
import { useItems } from "../items-provider";
import { tagChoices } from "../tag-choices";
import { rankTags } from "../tags";
import { useEntry } from "./use-entry-form";

/** The tags of an Item. New ones are made by typing them. */
export function TagsLine() {
	const { m } = useI18n();
	const { draft, change, fresh } = useEntry();
	const { items, tags: known, tagColor } = useItems();
	const { tags, vaultId } = draft;
	const inThisVault = useMemo(
		() =>
			rankTags(items.filter((item) => item.vaultId === vaultId)).slice(0, 5),
		[items, vaultId],
	);
	const options = useMemo(
		() => [
			...tagChoices(known, tagColor),
			...tags
				.filter((tag) => !known.includes(tag))
				.map((tag) => ({ value: tag, label: tag, sign: <IconTag /> })),
		],
		[known, tagColor, tags],
	);
	if (!draft.lines.includes("tags")) return null;
	const setTags = (next: string[]) =>
		change((now) => ({
			...now,
			tags: next,
			lines:
				next.length > 0
					? now.lines
					: now.lines.filter((line) => line !== "tags"),
		}));
	return (
		<FieldGroup label={m.tags()}>
			<ChosenManyField
				choices={options.filter(({ value }) => tags.includes(value))}
				onRemove={(removed) => setTags(tags.filter((tag) => tag !== removed))}
				removeLabel={({ label }) => m.tag_remove({ tag: label })}
				addButton={(more) => (
					<ManyChooser
						title={m.tags()}
						ask={m.tag_find_or_make()}
						options={options}
						first={inThisVault}
						firstLabel={m.tags_in_this_vault()}
						values={tags}
						startsOpen={fresh === "tags"}
						onApply={setTags}
						applyLabel={m.ui_apply()}
						createLabel={(tag) => m.tag_new({ tag })}
						trigger={
							<Button variant="quiet" className="h-7 px-2 phone:h-9">
								<IconPlus />
								{more > 0 ? m.ui_and_more({ count: more }) : m.tag()}
							</Button>
						}
					/>
				)}
			/>
		</FieldGroup>
	);
}

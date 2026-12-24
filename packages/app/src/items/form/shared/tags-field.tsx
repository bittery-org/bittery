import { useI18n } from "@bittery/i18n/react";
import {
	Button,
	type Choice,
	ChosenManyField,
	Label,
	ManyChooser,
} from "@bittery/ui";
import { IconPlus, IconTag } from "@bittery/ui/icons";
import { FormSection } from "./form-section";

/** The tags of an Item. New ones are made by typing them. */
export function TagsField({
	tags,
	choices,
	onChange,
}: {
	tags: readonly string[];
	/** Every tag that the Account has. */
	choices: readonly Choice[];
	onChange: (tags: string[]) => void;
}) {
	const { m } = useI18n();
	const known = new Set(choices.map(({ value }) => value));
	const options = [
		...choices,
		...tags
			.filter((tag) => !known.has(tag))
			.map((tag) => ({ value: tag, label: tag, sign: <IconTag /> })),
	];
	return (
		<FormSection>
			<div className="space-y-2">
				<Label>{m.tags()}</Label>
				<ChosenManyField
					choices={options.filter(({ value }) => tags.includes(value))}
					onRemove={(removed) =>
						onChange(tags.filter((tag) => tag !== removed))
					}
					removeLabel={({ label }) => m.tag_remove({ tag: label })}
					addButton={(more) => (
						<ManyChooser
							title={m.tags()}
							ask={m.tag_find()}
							options={options}
							values={tags}
							onApply={onChange}
							applyLabel={m.ui_apply()}
							createLabel={(tag) => m.tag_new({ tag })}
							trigger={
								<Button variant="quiet" className="h-7 px-2">
									<IconPlus />
									{more > 0 ? m.ui_and_more({ count: more }) : m.tag()}
								</Button>
							}
						/>
					)}
				/>
			</div>
		</FormSection>
	);
}

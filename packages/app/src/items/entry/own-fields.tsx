import { useI18n } from "@bittery/i18n/react";
import type { CustomField } from "@bittery/shared/types";
import { Input, LabelInput, SecretInput } from "@bittery/ui";
import { EntryLine } from "./lines";
import { useEntry } from "./use-entry-form";

/** Fields that somebody names themselves. */
export function OwnFields() {
	const { draft } = useEntry();
	return draft.fields.map((field) => <OwnField key={field.id} field={field} />);
}

function OwnField({ field }: { field: CustomField }) {
	const { m } = useI18n();
	const { start, change, fresh } = useEntry();
	const set = (part: Partial<CustomField>) =>
		change((now) => ({
			...now,
			fields: now.fields.map((each) =>
				each.id === field.id ? { ...each, ...part } : each,
			),
		}));
	const isNew = !start.fields.some(({ id }) => id === field.id);
	const value = {
		"aria-label": field.label || m.form_field_value(),
		value: field.value,
		onValueChange: (next: string) => set({ value: next }),
	};
	return (
		<EntryLine
			list="fields"
			id={field.id}
			name={field.label || m.item_value_field()}
			label={
				<LabelInput
					aria-label={m.form_field_name()}
					placeholder={m.form_field_name()}
					value={field.label}
					autoFocus={fresh === field.id}
					onChange={(event) => set({ label: event.target.value })}
				/>
			}
		>
			{field.type === "password" ? (
				<SecretInput {...value} isOpen={isNew} />
			) : (
				<Input {...value} />
			)}
		</EntryLine>
	);
}

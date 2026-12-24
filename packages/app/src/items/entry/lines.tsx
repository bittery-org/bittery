import { useI18n } from "@bittery/i18n/react";
import { Button, Field, FieldGroup, IconButton, Input } from "@bittery/ui";
import { IconCircleMinus } from "@bittery/ui/icons";
import type { ComponentProps, ReactNode } from "react";
import {
	bringBack,
	type ListName,
	type OptionalLine,
	type Problem,
	removeEntry,
	removeLine,
	type TextName,
} from "./draft";
import { useEntry } from "./use-entry-form";

type InputProps = ComponentProps<typeof Input>;
type LineProps = Omit<ComponentProps<typeof Field>, "label" | "aside"> & {
	/** Several controls that each have a name, below each other. */
	isGroup?: boolean;
};

/** What an input needs to hold one text of the Item. */
export function useText(name: TextName) {
	const { draft, write, fresh } = useEntry();
	return {
		id: name,
		value: draft.text[name],
		onValueChange: (value: string) => write(name, value),
		autoFocus: fresh === name || undefined,
	};
}

/** What to say about a line that cannot be saved like this. */
export function useProblem(name: Problem): string | undefined {
	const { m } = useI18n();
	const { problem } = useEntry();
	if (problem !== name) return undefined;
	return {
		title: m.form_problem_title,
		cardNumber: m.form_problem_card_number,
		expiryDate: m.form_problem_expiry,
		dateOfBirth: m.form_problem_birthday,
		totpSecret: m.form_problem_key,
		vault: m.form_problem_vault,
	}[name]();
}

/** A line that every Item of its kind has. */
export function TextLine({
	name,
	label,
	hint,
	error,
	...props
}: { name: TextName; label: string } & Pick<
	ComponentProps<typeof Field>,
	"hint" | "error"
> &
	Omit<InputProps, "name">) {
	const text = useText(name);
	return (
		<Field label={label} hint={hint} error={error}>
			<Input {...text} {...props} />
		</Field>
	);
}

/** A line that somebody has added and can take away again. */
export function OptionalLineOf({
	line,
	label,
	...props
}: {
	line: Exclude<OptionalLine, "tags">;
	label: string;
} & LineProps) {
	const { draft, change } = useEntry();
	if (!draft.lines.includes(line)) return null;
	return (
		<Removable
			id={line}
			label={label}
			onRemove={() => change((now) => removeLine(now, line), "more")}
			{...props}
		/>
	);
}

/** One entry of a list, like an own field or a further website. */
export function EntryLine({
	list,
	id,
	...props
}: {
	list: ListName;
	id: string;
	label: ReactNode;
	/** For a line whose word is not a text. */
	name?: string;
} & LineProps) {
	const { change } = useEntry();
	return (
		<Removable
			id={id}
			onRemove={() => change((now) => removeEntry(now, list, id), "more")}
			{...props}
		/>
	);
}

/** What goes only goes when the form is saved. Until then somebody can bring it back. */
function Removable({
	id,
	label,
	name = typeof label === "string" ? label : "",
	isGroup = false,
	onRemove,
	...props
}: {
	id: string;
	label: ReactNode;
	name?: string;
	onRemove: () => void;
} & LineProps) {
	const { m } = useI18n();
	const { draft, change } = useEntry();
	if (draft.removed.includes(id))
		return (
			<Field
				label={
					<span className="self-center text-ink-quiet text-small leading-5 line-through">
						{name}
					</span>
				}
			>
				<Gone onBringBack={() => change((now) => bringBack(now, id), id)} />
			</Field>
		);
	const aside = (
		<IconButton
			label={m.form_remove({ name })}
			onClick={onRemove}
			className="text-ink-quiet phone:-mx-1 phone:size-11"
		>
			<IconCircleMinus />
		</IconButton>
	);
	return isGroup ? (
		<FieldGroup hasLines label={name} aside={aside}>
			{props.children}
		</FieldGroup>
	) : (
		<Field label={label} aside={aside} {...props} />
	);
}

/** Stands where something was that goes when the form is saved. */
export function Gone({ onBringBack }: { onBringBack: () => void }) {
	const { m } = useI18n();
	return (
		<>
			<span className="flex min-h-9 flex-1 items-center pl-inset text-ink-quiet text-small phone:min-h-11 phone:pl-0">
				{m.form_goes_when_saved()}
			</span>
			<Button autoFocus onClick={onBringBack} className="phone:h-11">
				{m.form_bring_back()}
			</Button>
		</>
	);
}

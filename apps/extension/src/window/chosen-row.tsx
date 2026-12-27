import { type Choice, cn } from "@bittery/ui";
import { IconChevronDown } from "@bittery/ui/icons";
import type { ComponentProps } from "react";
import { RowWords, rowLine } from "@/look/row";

/** The trigger of a `Chooser` in a question: the row that is chosen, as a button. */
export const ChosenRow = ({
	label,
	choice,
	...props
}: ComponentProps<"button"> & {
	/** What is chosen here, for a screen reader: "Account". */
	label: string;
	choice: Choice | undefined;
}) => (
	<button
		type="button"
		aria-label={choice ? `${label}: ${choice.label}` : label}
		className={cn(
			rowLine,
			"rounded-full bg-key pr-5 pl-3 shadow-key outline-none hover:bg-key-hover focus-visible:shadow-ring",
		)}
		{...props}
	>
		{choice?.sign}
		<RowWords title={choice?.label} note={choice?.detail} />
		<IconChevronDown className="text-ink-soft" />
	</button>
);

import { cn, FieldGroup } from "@bittery/ui";
import { IconChevronDown } from "@bittery/ui/icons";
import { type ReactNode, useState } from "react";

/** One quiet line that says enough for most, and opens if there is more. */
export function Foldable({
	label,
	summary,
	testId,
	children,
}: {
	label: string;
	summary: string;
	testId: string;
	/** Only there while it is open. Without it the line says everything. */
	children?: ReactNode;
}) {
	return (
		<FieldGroup label={label} hasLines>
			<div className="min-w-0 flex-1 pl-inset phone:pl-0" data-testid={testId}>
				{children ? (
					<Unfolding
						summary={summary}
						className="flex h-9 text-ink-soft phone:h-11"
					>
						{children}
					</Unfolding>
				) : (
					<p className="flex h-9 items-center text-ink-quiet">{summary}</p>
				)}
			</div>
		</FieldGroup>
	);
}

/** A button of one line, and what it opens below it. */
export function Unfolding({
	summary,
	className,
	children,
}: {
	summary: string;
	className: string;
	children: ReactNode;
}) {
	const [isOpen, setIsOpen] = useState(false);
	return (
		<>
			<button
				type="button"
				aria-expanded={isOpen}
				onClick={() => setIsOpen(!isOpen)}
				className={cn(
					"items-center gap-1.5 rounded-in transition-colors hover:text-ink [&_svg]:size-3.5 [&_svg]:transition-transform aria-expanded:[&_svg]:rotate-180",
					className,
				)}
			>
				{summary}
				<IconChevronDown />
			</button>
			{isOpen && children}
		</>
	);
}

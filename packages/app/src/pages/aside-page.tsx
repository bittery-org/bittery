import { cn, Paper } from "@bittery/ui";
import type { ReactNode } from "react";

/** The head of a page beside the three places of the app, like Trash. */
export function AsideTitle({
	title,
	children,
}: {
	title: string;
	/** What can be done with all of it. */
	children?: ReactNode;
}) {
	return (
		<div
			data-moves
			className="steps-back mt-3 mb-3 flex min-h-9 items-center justify-between gap-3 pl-inset phone:mt-4"
		>
			<h1 className="font-semibold text-title leading-[1.3] tracking-title">
				{title}
			</h1>
			{children}
		</div>
	);
}

/** The one sentence below it. */
export const AsideLead = ({ children }: { children: ReactNode }) => (
	<p
		data-moves
		className="steps-back -mt-1.5 mb-4 max-w-xl text-pretty px-inset text-ink-soft"
	>
		{children}
	</p>
);

/** Rows with two lines beside each name, below one sentence. */
export function AsideRows({
	title,
	lead,
	className,
	children,
}: {
	title: string;
	lead: string;
	className?: string;
	children: ReactNode;
}) {
	return (
		<>
			<AsideLead>{lead}</AsideLead>
			<Paper
				aria-label={title}
				className={cn(
					// Beside three lines the picture belongs to the first.
					"phone:[&_[data-travels=picture]]:mt-3 phone:[&_[data-travels=picture]]:self-start",
					className,
				)}
			>
				{children}
			</Paper>
		</>
	);
}

export const asideColumns =
	"grid-cols-[var(--spacing-tile)_minmax(0,1fr)_minmax(0,1.12fr)_minmax(8.75rem,auto)] pr-1.5";

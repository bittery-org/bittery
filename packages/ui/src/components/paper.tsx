import type { ComponentProps, ReactNode } from "react";
import { cn } from "../lib/utils";

/** The sheet under a list of rows: white paper in the light, nothing in the dark and on the phone. */
export function Paper({ className, children, ...props }: ComponentProps<"ul">) {
	return (
		<ul
			data-moves
			data-paper
			className={cn(
				"paper relative rounded-box before:pointer-events-none before:absolute before:inset-0 before:rounded-[inherit] before:bg-paper before:shadow-paper",
				className,
			)}
			{...props}
		>
			{children}
		</ul>
	);
}

/**
 * Rows that belong together, under a heading that stays below the search while the page scrolls.
 * `heading` is a word, or a button if there is a place behind it.
 */
export function RowGroup({
	heading,
	children,
}: {
	heading: ReactNode;
	children: ReactNode;
}) {
	return (
		<section className="mt-3 [--card-top:3.5rem] first-of-type:mt-0">
			<h2
				data-moves
				className="steps-back sticky top-(--below-frame) z-4 flex h-10 items-center font-strong text-ink text-row before:pointer-events-none before:absolute before:-inset-x-9 before:-top-px before:-bottom-2.5 before:-z-1 before:bg-linear-to-b before:from-[calc(100%-0.75rem)] before:from-page before:to-transparent phone:h-11 phone:text-lead phone:before:-inset-x-4"
			>
				{heading}
			</h2>
			<div className="mt-2 phone:mt-1">{children}</div>
		</section>
	);
}

/** What a paper has in common, in quiet words above it. */
export const PaperHeading = ({ className, ...props }: ComponentProps<"h2">) => (
	<h2
		data-moves
		className={cn(
			"steps-back mt-5 mb-1.5 flex min-h-6 items-center text-pretty px-inset font-medium text-ink-quiet text-tiny leading-4.5",
			className,
		)}
		{...props}
	/>
);

/** The heading of a group that is only a word: a letter, a time, a tag. */
export const GroupWord = ({ children }: { children: ReactNode }) => (
	<span className="px-inset text-ink-soft text-small">{children}</span>
);

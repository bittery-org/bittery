import { cn } from "../lib/utils";

/** How far somebody is: one mark for each step. Whoever shows it gives it a role and a name. */
export function StepMarks({
	done,
	of,
	isWide = false,
}: {
	done: number;
	of: number;
	/** The marks share the whole width. */
	isWide?: boolean;
}) {
	return (
		<span aria-hidden className="flex gap-1.25">
			{Array.from({ length: of }, (_, step) => (
				<i
					// biome-ignore lint/suspicious/noArrayIndexKey: a step is nothing but its number
					key={step}
					className={cn(
						"h-0.75 rounded-full",
						isWide ? "flex-1" : "w-5.5",
						step < done ? "bg-brand" : "bg-line-strong",
					)}
				/>
			))}
		</span>
	);
}

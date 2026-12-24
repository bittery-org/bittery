import type { ComponentProps, ReactNode } from "react";
import { cn } from "../lib/utils";

/** A short list inside a card or a dialog, where `Paper` would be a sheet on a sheet. */
export const Lines = ({ className, ...props }: ComponentProps<"ul">) => (
	<ul className={cn("w-full", className)} {...props} />
);

/** One of them: who or what it is, and what can be done with it at its right end. */
export function Line({
	picture,
	title,
	detail,
	end,
	className,
	children,
	...props
}: Omit<ComponentProps<"li">, "title"> & {
	picture?: ReactNode;
	title: ReactNode;
	detail?: ReactNode;
	end?: ReactNode;
	/** Below the line, if there is more to say. */
	children?: ReactNode;
}) {
	return (
		<li
			className={cn(
				// The line takes no room, so that every row has the same height.
				"shadow-[0_-1px_0_var(--color-line)] first:shadow-none",
				className,
			)}
			{...props}
		>
			<div
				className={cn(
					"flex min-h-11 items-center gap-3 [&>.lucide]:text-ink-quiet",
					detail && "min-h-13",
				)}
			>
				{picture}
				<div className="min-w-0 flex-1 py-1.5">
					<div className="truncate leading-5">{title}</div>
					{detail && (
						<p className="text-ink-quiet text-small leading-4.5 [overflow-wrap:anywhere]">
							{detail}
						</p>
					)}
				</div>
				{end}
			</div>
			{children}
		</li>
	);
}

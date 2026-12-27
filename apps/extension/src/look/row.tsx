import { cn } from "@bittery/ui";
import type { ReactNode } from "react";

export const rowLook =
	"group/row relative rounded-in outline-none before:absolute before:top-0 before:right-(--row-edge) before:left-[calc(var(--row-edge)+var(--spacing-tile)+var(--spacing-mid))] before:h-px before:bg-line first:before:hidden hover:bg-hover hover:before:hidden focus-visible:bg-quiet-strong focus-visible:shadow-ring data-on:bg-quiet-strong data-on:before:hidden [[data-row]:is(:hover,[data-on],[data-open])+&]:before:hidden";

/** What is in it lies on one axis. */
export const rowLine =
	"flex min-h-row w-full items-center gap-mid px-(--row-edge) text-left";

export function RowWords({
	title,
	note,
	place,
	children,
	className,
}: {
	title: ReactNode;
	note?: ReactNode;
	/** In which Vault it lies, at the right end of the first line. */
	place?: ReactNode;
	/** A third line, for what somebody has to have read. */
	children?: ReactNode;
	className?: string;
}) {
	return (
		<span className={cn("min-w-0 flex-1", className)}>
			<span className="flex items-center gap-2.5">
				<b className="min-w-0 flex-1 truncate font-medium text-value leading-5">
					{title}
				</b>
				{place}
			</span>
			{note && (
				<span className="block truncate text-ink-soft text-row leading-4.75">
					{note}
				</span>
			)}
			{children}
		</span>
	);
}

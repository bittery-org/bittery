import { cn } from "@bittery/ui";
import type { ComponentProps, ReactNode } from "react";

/** Something to do at a field that is no entry: its sign, what it does, and below that what it is for. */
export function MenuRow({
	sign,
	signColor,
	title,
	note,
	onClick,
}: Pick<ComponentProps<"button">, "onClick"> & {
	sign: ReactNode;
	signColor: "text-brand" | "text-accent-ink";
	title: string;
	note?: string | false;
}) {
	return (
		<button
			type="button"
			role="menuitem"
			onClick={onClick}
			className="flex min-h-12 w-full items-center gap-2.5 rounded-in px-2 text-left outline-none hover:bg-hover focus-visible:bg-hover focus-visible:shadow-ring"
		>
			<span
				className={cn(
					"grid size-8 shrink-0 place-items-center rounded-in bg-quiet",
					signColor,
				)}
			>
				{sign}
			</span>
			<span className="min-w-0 flex-1">
				<span className="block truncate font-medium text-row leading-5">
					{title}
				</span>
				{note && (
					<span className="block truncate text-ink-soft text-small leading-4.5">
						{note}
					</span>
				)}
			</span>
		</button>
	);
}

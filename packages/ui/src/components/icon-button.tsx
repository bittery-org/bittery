import type { ComponentProps } from "react";
import { cn } from "../lib/utils";
import { WithTip } from "./tooltip";

/** A sign that does something. The words are for a screen reader and for the tip alike. */
export function IconButton({
	label,
	keys,
	className,
	...props
}: ComponentProps<"button"> & { label: string; keys?: string }) {
	return (
		<WithTip text={label} keys={keys}>
			<button
				type="button"
				aria-label={label}
				className={cn(
					"relative inline-grid size-tap phone:after:absolute phone:after:-inset-1 shrink-0 place-items-center rounded-full text-ink-soft transition-colors hover:bg-quiet-strong hover:text-ink disabled:pointer-events-none disabled:opacity-45 aria-expanded:bg-quiet-strong aria-expanded:text-ink aria-pressed:text-ink aria-pressed:[&_svg]:fill-current",
					className,
				)}
				{...props}
			/>
		</WithTip>
	);
}

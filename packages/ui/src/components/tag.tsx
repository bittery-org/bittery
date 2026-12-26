import type { ComponentProps } from "react";
import { IconX } from "../icons";
import { cn } from "../lib/utils";

const TAG_COLORS = 10;

/** Always beside the word, never instead of it. */
export function TagDot({
	color,
	className,
}: {
	color: number;
	className?: string;
}) {
	return (
		<span
			aria-hidden
			style={{ background: `var(--color-tag-${color % TAG_COLORS})` }}
			className={cn("size-2 shrink-0 rounded-full", className)}
		/>
	);
}

const chip =
	"finger inline-flex h-7 min-w-0 items-center gap-2 rounded-full bg-quiet px-2.5 text-small transition-colors hover:bg-quiet-strong phone:h-8 phone:px-3";

/** A tag. A click shows everything that has it. */
export function Tag({
	color,
	children,
	className,
	...props
}: Omit<ComponentProps<"button">, "color"> & { color: number }) {
	return (
		<button type="button" className={cn(chip, className)} {...props}>
			<TagDot color={color} />
			<span className="truncate">{children}</span>
		</button>
	);
}

/** What a list is limited to, above it. A click takes the limit away. */
export function FilterTag({
	color,
	children,
	className,
	...props
}: Omit<ComponentProps<"button">, "color"> & { color?: number }) {
	return (
		<button
			type="button"
			className={cn(chip, "gap-1.5 text-ink phone:h-7 phone:px-2.5", className)}
			{...props}
		>
			{color !== undefined && <TagDot color={color} />}
			<span className="truncate">{children}</span>
			<IconX className="size-3.5 text-ink-quiet" />
		</button>
	);
}

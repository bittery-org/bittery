import { cn } from "@bittery/ui";
import { IconCircleAlert, IconTriangleAlert } from "@bittery/ui/icons";
import type { ComponentProps, ReactNode } from "react";

/** A card, an open entry, a list. What lies in it stands 16 pixels from its edge, and its rows reach out to 6. */
export const surface = "surface rounded-box bg-lift bg-sheet shadow-raise";

export const Surface = ({ className, ...props }: ComponentProps<"section">) => (
	<section className={cn(surface, "mx-3 p-4", className)} {...props} />
);

/** Something to know before somebody goes on. */
export function Note({
	sign,
	title,
	children,
	...props
}: Pick<ComponentProps<"div">, "role"> & {
	sign: "warning" | "hint";
	title: string;
	children: ReactNode;
}) {
	const Sign = sign === "warning" ? IconTriangleAlert : IconCircleAlert;
	return (
		<div
			className="flex gap-2.5 rounded-in bg-quiet px-3.5 py-2.75 text-small leading-4.5"
			{...props}
		>
			<Sign className="mt-px text-symbol" />
			<div className="text-pretty text-ink-soft">
				<b className="block font-medium text-ink">{title}</b>
				{children}
			</div>
		</div>
	);
}

import { cn } from "../lib/utils.js";

/** A line that only divides visually; screen readers skip it. */
function Separator({ className, ...props }: React.ComponentProps<"div">) {
	return (
		<div
			data-slot="separator"
			className={cn("h-[1px] w-full shrink-0 bg-border", className)}
			{...props}
		/>
	);
}

export { Separator };

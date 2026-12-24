import { Switch as BaseSwitch } from "@base-ui/react/switch";
import { cn } from "../lib/utils";

/** On or off, and it counts at once. Put it in a `<label>` with its words. */
export function Switch({ className, ...props }: BaseSwitch.Root.Props) {
	return (
		<BaseSwitch.Root
			className={cn(
				"relative h-4.5 w-7.5 shrink-0 cursor-pointer rounded-full bg-line-strong transition-colors data-checked:bg-main data-disabled:opacity-45",
				className,
			)}
			{...props}
		>
			<BaseSwitch.Thumb className="absolute top-0.5 left-0.5 size-3.5 rounded-full bg-white shadow-[0_1px_2px_oklch(0_0_0/0.35)] transition-transform ease-move data-checked:translate-x-3" />
		</BaseSwitch.Root>
	);
}

import { Select as SelectPrimitive } from "@base-ui/react/select";
import { Check, ChevronDown, ChevronUp } from "lucide-react";
import type * as React from "react";
import { cn } from "../lib/utils.js";

/**
 * `SelectValue` shows the label that `items` gives for the value; without `items` it needs children.
 * No option here stands for "nothing", so a change never reports `null`.
 */
function Select<Value>({
	onValueChange,
	...props
}: Omit<SelectPrimitive.Root.Props<Value>, "onValueChange" | "multiple"> & {
	onValueChange?: (value: Value) => void;
}) {
	return (
		<SelectPrimitive.Root
			onValueChange={(value) => {
				if (value !== null) onValueChange?.(value);
			}}
			{...props}
		/>
	);
}

function SelectValue({ ...props }: SelectPrimitive.Value.Props) {
	return <SelectPrimitive.Value data-slot="select-value" {...props} />;
}

function SelectTrigger({
	className,
	children,
	...props
}: SelectPrimitive.Trigger.Props) {
	return (
		<SelectPrimitive.Trigger
			data-slot="select-trigger"
			className={cn(
				"flex h-8 w-full items-center justify-between gap-2 whitespace-nowrap rounded-md border border-input bg-transparent px-2.5 py-2 text-sm outline-none ring-offset-background placeholder:text-muted-foreground focus-visible:border-ring focus-visible:ring-[3px] focus-visible:ring-ring/30 disabled:cursor-not-allowed disabled:opacity-50 dark:bg-input/20 [&>span]:line-clamp-1",
				className,
			)}
			{...props}
		>
			{children}
			<SelectPrimitive.Icon
				render={<ChevronDown className="h-4 w-4 opacity-50" />}
			/>
		</SelectPrimitive.Trigger>
	);
}

const scrollArrowClassName =
	"z-10 flex w-full cursor-default items-center justify-center bg-popover py-1";

function SelectContent({
	className,
	children,
	...props
}: SelectPrimitive.Popup.Props) {
	return (
		<SelectPrimitive.Portal>
			<SelectPrimitive.Positioner
				align="start"
				sideOffset={4}
				alignItemWithTrigger={false}
				className="isolate z-50"
			>
				<SelectPrimitive.Popup
					data-slot="select-content"
					className={cn(
						"data-closed:fade-out-0 data-open:fade-in-0 data-closed:zoom-out-95 data-open:zoom-in-95 data-[side=bottom]:slide-in-from-top-2 data-[side=left]:slide-in-from-right-2 data-[side=right]:slide-in-from-left-2 data-[side=top]:slide-in-from-bottom-2 relative min-w-[max(8rem,var(--anchor-width))] overflow-hidden rounded-lg border bg-popover text-popover-foreground shadow-pop outline-hidden data-closed:animate-out data-open:animate-in",
						className,
					)}
					{...props}
				>
					<SelectPrimitive.ScrollUpArrow
						className={cn(scrollArrowClassName, "top-0")}
					>
						<ChevronUp className="h-4 w-4" />
					</SelectPrimitive.ScrollUpArrow>
					<SelectPrimitive.List className="max-h-[min(24rem,var(--available-height))] scroll-py-6 overflow-y-auto p-1 [scrollbar-width:none]">
						{children}
					</SelectPrimitive.List>
					<SelectPrimitive.ScrollDownArrow
						className={cn(scrollArrowClassName, "bottom-0")}
					>
						<ChevronDown className="h-4 w-4" />
					</SelectPrimitive.ScrollDownArrow>
				</SelectPrimitive.Popup>
			</SelectPrimitive.Positioner>
		</SelectPrimitive.Portal>
	);
}

function SelectItem({
	className,
	children,
	description,
	...props
}: SelectPrimitive.Item.Props & {
	description?: React.ReactNode;
}) {
	return (
		<SelectPrimitive.Item
			data-slot="select-item"
			className={cn(
				"relative flex w-full cursor-default select-none items-center gap-2 rounded-sm py-1.5 pr-8 pl-2 text-sm outline-none focus:bg-accent focus:text-accent-foreground data-disabled:pointer-events-none data-disabled:opacity-50",
				description && "items-start py-2",
				className,
			)}
			{...props}
		>
			<span className="absolute right-2 mt-0.5 flex h-3.5 w-3.5 items-center justify-center">
				<SelectPrimitive.ItemIndicator>
					<Check className="h-4 w-4" />
				</SelectPrimitive.ItemIndicator>
			</span>
			<div>
				<SelectPrimitive.ItemText render={<span />}>
					{children}
				</SelectPrimitive.ItemText>
				{description && (
					<div className="text-muted-foreground text-xs">{description}</div>
				)}
			</div>
		</SelectPrimitive.Item>
	);
}

export { Select, SelectValue, SelectTrigger, SelectContent, SelectItem };

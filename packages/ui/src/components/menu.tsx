import { Menu as BaseMenu } from "@base-ui/react/menu";
import type { ReactNode } from "react";
import { IconCheck } from "../icons";
import { cn, portalLayer } from "../lib/utils";

/** What a menu and the chooser have in common. On the phone both come from below, for the thumb. */
export const floatingSurface =
	"rounded-box bg-lift bg-sheet shadow-raise outline-none transition-[opacity,transform] duration-140 ease-move data-starting-style:-translate-y-1 data-starting-style:scale-[0.985] data-starting-style:opacity-0 data-ending-style:opacity-0 data-ending-style:duration-110 phone:data-starting-style:translate-y-4 phone:data-starting-style:scale-100";
export const floatingPlace =
	"phone:!fixed phone:!inset-x-2 phone:!top-auto phone:!bottom-[calc(0.5rem+env(safe-area-inset-bottom))] phone:!w-auto phone:!transform-none";

export const Menu = BaseMenu.Root;
export const MenuTrigger = BaseMenu.Trigger;

export function MenuContent({
	className,
	align = "end",
	side,
	children,
}: {
	className?: string;
	children: ReactNode;
} & Pick<BaseMenu.Positioner.Props, "align" | "side">) {
	return (
		<BaseMenu.Portal className={portalLayer}>
			<BaseMenu.Positioner
				align={align}
				side={side}
				sideOffset={6}
				className={floatingPlace}
			>
				<BaseMenu.Popup
					data-layer
					className={cn(
						floatingSurface,
						"max-h-(--available-height) min-w-52 overflow-y-auto p-1.5",
						className,
					)}
				>
					{children}
				</BaseMenu.Popup>
			</BaseMenu.Positioner>
		</BaseMenu.Portal>
	);
}

const item =
	"flex h-8 w-full select-none items-center gap-2.5 rounded-in px-2.5 font-quiet text-small outline-none focus-visible:shadow-ring data-highlighted:bg-quiet-strong data-disabled:pointer-events-none data-disabled:opacity-45 phone:h-12 phone:px-3.5 phone:text-row [&_.lucide]:text-ink-soft";

/** `isDangerous` things stand last, below a line. */
export function MenuItem({
	className,
	isDangerous,
	...props
}: BaseMenu.Item.Props & { isDangerous?: boolean }) {
	return (
		<BaseMenu.Item
			className={cn(
				item,
				isDangerous && "text-danger-ink [&_.lucide]:text-danger-ink",
				className,
			)}
			{...props}
		/>
	);
}

/** One of several, like the order of a list. The chosen one has a check. */
export function MenuChoice<Value extends string>({
	value,
	onChange,
	options,
}: {
	value: Value;
	onChange: (value: Value) => void;
	options: readonly { value: Value; label: string; sign?: ReactNode }[];
}) {
	return (
		<BaseMenu.RadioGroup value={value} onValueChange={onChange}>
			{options.map((option) => (
				<BaseMenu.RadioItem
					key={option.value}
					value={option.value}
					closeOnClick
					className={item}
				>
					{option.sign}
					<span className="flex-1">{option.label}</span>
					<BaseMenu.RadioItemIndicator>
						<IconCheck />
					</BaseMenu.RadioItemIndicator>
				</BaseMenu.RadioItem>
			))}
		</BaseMenu.RadioGroup>
	);
}

export const MenuLabel = ({ children }: { children: ReactNode }) => (
	<p className="px-2.5 pt-2 pb-1 font-medium text-ink-quiet text-tiny phone:px-3.5">
		{children}
	</p>
);

export const MenuSeparator = () => (
	<BaseMenu.Separator className="-mx-1.5 my-1.5 h-px bg-line" />
);

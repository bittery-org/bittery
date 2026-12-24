import { Radio } from "@base-ui/react/radio";
import { RadioGroup } from "@base-ui/react/radio-group";
import type { ReactNode } from "react";
import { IconCheck } from "../icons";
import { cn } from "../lib/utils";
import { SIGN_COLORS, type SignColor } from "./color-sign";

const row = "grid grid-cols-8 gap-1";
const square =
	"grid h-9 cursor-pointer place-items-center rounded-in transition-colors phone:h-11";

/** One of the eight colours of a `ColorSign`. */
export function ColorChoice({
	label,
	value,
	onChange,
	nameOf,
}: {
	label: string;
	value: SignColor;
	onChange: (value: SignColor) => void;
	/** What the colour is called. Nobody has to tell them apart by eye. */
	nameOf: (color: SignColor) => string;
}) {
	return (
		<RadioGroup
			aria-label={label}
			value={value}
			onValueChange={onChange}
			className={row}
		>
			{SIGN_COLORS.map((color) => (
				<Radio.Root
					key={color}
					value={color}
					aria-label={nameOf(color)}
					title={nameOf(color)}
					style={{ color: `var(--color-vault-${color})` }}
					className={cn(square, "group/color")}
				>
					<span className="grid size-5 place-items-center rounded-full bg-current transition-transform group-hover/color:scale-112 group-data-checked/color:scale-112">
						<IconCheck className="size-3 stroke-3 text-page opacity-0 group-data-checked/color:opacity-100" />
					</span>
				</Radio.Root>
			))}
		</RadioGroup>
	);
}

/** One of many signs. All of them are in sight. */
export function SignChoice({
	label,
	value,
	onChange,
	options,
}: {
	label: string;
	/** Nothing while a picture takes the place of the sign. */
	value: string | null;
	onChange: (value: string) => void;
	options: readonly { value: string; label: string; sign: ReactNode }[];
}) {
	return (
		<RadioGroup
			aria-label={label}
			value={value ?? ""}
			onValueChange={onChange}
			className={row}
		>
			{options.map((option) => (
				<Radio.Root
					key={option.value}
					value={option.value}
					aria-label={option.label}
					title={option.label}
					className={cn(
						square,
						"text-ink-soft hover:bg-hover hover:text-ink data-checked:bg-key data-checked:text-ink data-checked:shadow-key [&_svg]:size-4.5",
					)}
				>
					{option.sign}
				</Radio.Root>
			))}
		</RadioGroup>
	);
}

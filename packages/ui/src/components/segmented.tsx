import { Radio } from "@base-ui/react/radio";
import { RadioGroup } from "@base-ui/react/radio-group";
import type { ReactNode } from "react";
import { cn } from "../lib/utils";

/** Two to five possibilities that all fit beside each other. A choice counts at once. */
export function Segmented<Value extends string | number>({
	label,
	value,
	onChange,
	options,
	className,
}: {
	label: string;
	value: Value;
	onChange: (value: Value) => void;
	options: readonly { value: Value; label: ReactNode }[];
	className?: string;
}) {
	return (
		<RadioGroup
			aria-label={label}
			value={value}
			onValueChange={(next) => onChange(next as Value)}
			className={cn(
				"inline-flex gap-0.5 rounded-full bg-well p-0.5 shadow-well phone:flex phone:w-full phone:flex-wrap phone:rounded-[1.5rem]",
				className,
			)}
		>
			{options.map((option) => (
				<Radio.Root
					key={option.value}
					value={option.value}
					className="inline-flex h-7 cursor-pointer select-none items-center justify-center whitespace-nowrap rounded-full px-3 text-ink-soft text-small transition-colors hover:text-ink data-checked:bg-key data-checked:font-medium data-checked:text-ink data-checked:shadow-key phone:h-auto phone:min-h-11 phone:min-w-fit phone:flex-1 phone:whitespace-normal phone:px-2.5 phone:py-1"
				>
					{option.label}
				</Radio.Root>
			))}
		</RadioGroup>
	);
}

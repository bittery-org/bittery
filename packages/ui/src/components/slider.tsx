import type { ComponentProps } from "react";
import { cn } from "../lib/utils";

/** A number that somebody drags. What is already covered is darker. */
export function Slider({
	value,
	min,
	max,
	onChange,
	className,
	...props
}: Omit<ComponentProps<"input">, "value" | "onChange"> & {
	value: number;
	min: number;
	max: number;
	onChange: (value: number) => void;
}) {
	const covered = ((value - min) / (max - min)) * 100;
	const track = `linear-gradient(to right, var(--color-ink-soft) ${covered}%, var(--color-line-strong) ${covered}%)`;
	return (
		<span className={cn("relative flex h-4.5 items-center", className)}>
			<span
				aria-hidden
				className="absolute inset-x-0 h-1 rounded-full"
				style={{ background: track }}
			/>
			<input
				type="range"
				value={value}
				min={min}
				max={max}
				onChange={(event) => onChange(event.target.valueAsNumber)}
				className="focus-visible:[&::-webkit-slider-thumb]:shadow-ring focus-visible:[&::-moz-range-thumb]:shadow-ring relative m-0 h-full outline-none w-full cursor-pointer appearance-none rounded-full bg-transparent [&::-moz-range-thumb]:size-3.75 [&::-moz-range-thumb]:rounded-full [&::-moz-range-thumb]:border-0 [&::-moz-range-thumb]:bg-white [&::-moz-range-thumb]:shadow-[0_1px_3px_oklch(0_0_0/0.4)] [&::-webkit-slider-thumb]:size-3.75 [&::-webkit-slider-thumb]:appearance-none [&::-webkit-slider-thumb]:rounded-full [&::-webkit-slider-thumb]:bg-white [&::-webkit-slider-thumb]:shadow-[0_0_0_0.5px_oklch(0_0_0/0.2),0_1px_3px_oklch(0_0_0/0.4)]"
				{...props}
			/>
		</span>
	);
}

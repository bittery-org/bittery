import { useI18n } from "@bittery/i18n/react";
import type { ComponentProps, ReactNode } from "react";
import { IconSearch, IconX } from "../icons";
import { cn } from "../lib/utils";
import { IconButton } from "./icon-button";

/** Belongs to the paper below: the same edges, and one axis for its sign and its words. */
export function SearchField({
	value,
	onChange,
	onClear,
	hint,
	className,
	...props
}: Omit<ComponentProps<"input">, "value" | "onChange"> & {
	value: string;
	onChange: (value: string) => void;
	/** Shows the X. Without it `hint` stands there, the keys that lead here. */
	onClear?: () => void;
	hint?: ReactNode;
}) {
	const { m } = useI18n();
	return (
		<div
			className={cn(
				"relative flex h-11 flex-1 items-center rounded-full bg-search shadow-search transition-[background-color,box-shadow] focus-within:shadow-[var(--shadow-search),0_0_0_1.5px_var(--color-brand)] hover:bg-[color-mix(in_oklch,var(--color-search),var(--color-ink)_2.5%)] phone:bg-lift phone:bg-sheet phone:shadow-float phone:focus-within:shadow-[var(--shadow-float),0_0_0_1.5px_var(--color-brand)]",
				className,
			)}
		>
			<IconSearch className="pointer-events-none absolute left-[calc(var(--spacing-inset)+(var(--spacing-tile)-1rem)/2)] text-ink-quiet phone:left-3 phone:size-4.5" />
			<input
				type="search"
				value={value}
				onChange={(event) => onChange(event.target.value)}
				autoComplete="off"
				autoCapitalize="off"
				spellCheck={false}
				enterKeyHint="go"
				className="h-full w-full text-ellipsis rounded-[inherit] bg-transparent pr-12 pl-[calc(var(--spacing-inset)*2+var(--spacing-tile))] outline-none placeholder:text-ink-quiet placeholder:opacity-100 focus-visible:outline-none phone:pr-10 phone:pl-10 [&::-webkit-search-cancel-button]:hidden"
				{...props}
			/>
			<span className="absolute right-2.5 flex items-center">
				{onClear ? (
					<IconButton
						label={value ? m.ui_search_clear() : m.ui_close()}
						onClick={onClear}
						className="size-6"
					>
						<IconX />
					</IconButton>
				) : (
					<span className="pr-0.5 phone:hidden">{hint}</span>
				)}
			</span>
		</div>
	);
}

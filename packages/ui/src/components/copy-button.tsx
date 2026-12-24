import { useI18n } from "@bittery/i18n/react";
import type { ReactNode } from "react";
import { IconCheck, IconCopy } from "../icons";
import { useJustCopied } from "../lib/clipboard";
import { cn } from "../lib/utils";
import { Button, type ButtonProps } from "./button";

const rolls =
	"col-start-1 row-start-1 transition-[transform,opacity] duration-slow ease-move";

/** Two signs in one place: after a copy the check draws itself over the other one. */
export function CopySign({ sign = <IconCopy /> }: { sign?: ReactNode }) {
	return (
		<span className="grid size-[1em] shrink-0 text-base [&_svg]:size-full">
			<span
				className={cn(
					rolls,
					"group-data-copied/copy:scale-60 group-data-copied/copy:opacity-0",
				)}
			>
				{sign}
			</span>
			<IconCheck className="col-start-1 row-start-1 stroke-[2.25] transition-[stroke-dashoffset] delay-60 duration-slow ease-move [stroke-dasharray:24] [stroke-dashoffset:24] group-data-copied/copy:[stroke-dashoffset:0]" />
		</span>
	);
}

/** Spread on whatever shows "Copied" with `CopySign`: a button of its own, a cell, a sign in a row. */
export function useCopied(place: string) {
	const isCopied = useJustCopied(place);
	return { "data-copied": isCopied || undefined };
}

/** Copies on click. The words roll over to "Copied" and the button turns bright for two seconds. */
export function CopyButton({
	place,
	className,
	children,
	end,
	...props
}: Omit<ButtonProps, "busy"> & {
	/** The same as in `copyText`. */
	place: string;
	children: string;
	/** Behind the words, like the keys that do the same. It makes room for "Copied". */
	end?: ReactNode;
}) {
	const { m } = useI18n();
	return (
		<Button
			{...useCopied(place)}
			className={cn(
				"group/copy data-copied:bg-done data-copied:bg-none data-copied:text-on-done data-copied:[&_svg]:text-current",
				className,
			)}
			{...props}
		>
			<CopySign />
			<span className="grid h-5 overflow-hidden leading-5">
				<span
					className={cn(
						rolls,
						"group-data-copied/copy:-translate-y-[110%] group-data-copied/copy:opacity-0",
					)}
				>
					{children}
				</span>
				<span
					aria-hidden
					className={cn(
						rolls,
						"translate-y-[110%] opacity-0 group-data-copied/copy:translate-y-0 group-data-copied/copy:opacity-100",
					)}
				>
					{m.ui_copied()}
				</span>
			</span>
			{end && (
				<span className="contents group-data-copied/copy:hidden">{end}</span>
			)}
		</Button>
	);
}
